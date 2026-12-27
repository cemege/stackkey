#![expect(
    clippy::cast_possible_truncation,
    reason = "Windows uses 32 bits for the sizes of small structures"
)]

use std::{env, ffi::OsStr, io, mem::offset_of, ptr};

use thiserror::Error;
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::{
        DI_ENUMSINGLEINF, DI_FLAGSEX_ALLOWEXCLUDEDDRVS, DICS_FLAG_GLOBAL, DIGCF_ALLCLASSES,
        DIGCF_PRESENT, DIREG_DEV, DiInstallDevice, HDEVINFO, SP_DEVINFO_DATA,
        SP_DEVINSTALL_PARAMS_W, SP_DRVINFO_DATA_V2_W, SP_DRVINFO_DETAIL_DATA_W, SPDIT_CLASSDRIVER,
        SPDRP_CLASSGUID, SPDRP_HARDWAREID, SetupDiBuildDriverInfoList, SetupDiCreateDevRegKeyW,
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiEnumDriverInfoW,
        SetupDiGetClassDevsW, SetupDiGetDeviceInstallParamsW, SetupDiGetDeviceRegistryPropertyW,
        SetupDiGetDriverInfoDetailW, SetupDiRestartDevices, SetupDiSetDeviceInstallParamsW,
        SetupDiSetDeviceRegistryPropertyW, SetupDiSetSelectedDriverW,
    },
    Foundation::{ERROR_INSUFFICIENT_BUFFER, INVALID_HANDLE_VALUE},
    System::Registry::{REG_MULTI_SZ, RegCloseKey, RegSetValueExW},
};

use crate::elevate::wide;

/// The USB identifiers of the Atmel bootloader in the `ATmega32U4`.
const BOOTLOADER: &str = r"USB\VID_03EB&PID_2FF4";

/// `winusb.inf` gives this identifier to its driver for all types of devices.
const WINUSB_ID: &str = r"USB\MS_COMP_WINUSB";

/// The device class of the driver in `winusb.inf`: "Universal Serial Bus devices".
const WINUSB_CLASS: &str = "{88BAE032-5A81-49F0-BC3D-A4FF138216D6}";

/// Programs find the device with this identifier. We made it for `StackKey`.
const INTERFACE: &str = "{6c1f5bd4-3f0b-4f0e-9a53-0d7c2a8e41b6}";

/// The reason why Windows did not connect the driver.
#[derive(Debug, Error)]
pub enum InstallError {
    /// There is no bootloader now.
    #[error("the bootloader is not connected")]
    NoDevice,
    /// Windows does not have its `WinUSB` driver.
    #[error("Windows does not have the WinUSB driver")]
    NoDriver,
    /// A Windows function failed.
    #[error("{function} failed: {source}")]
    Windows {
        /// The name of the function.
        function: &'static str,
        /// The error from Windows.
        source: io::Error,
    },
}

impl InstallError {
    fn last(function: &'static str) -> Self {
        let source = io::Error::last_os_error();
        Self::Windows { function, source }
    }

    /// An exit code for this error: the error code of Windows, or one of our own.
    /// Windows does not use bit 29. Thus the two types cannot be confused.
    #[must_use]
    pub fn code(&self) -> i32 {
        match self {
            Self::NoDevice => 0x2000_0001,
            Self::NoDriver => 0x2000_0002,
            Self::Windows { source, .. } => source.raw_os_error().unwrap_or(1),
        }
    }
}

/// Selects `WinUSB` as the driver of each connected `ATmega32U4` bootloader. This
/// needs administrator rights.
///
/// # Errors
///
/// Returns an error if there is no bootloader, or if Windows refuses the change.
pub fn install() -> Result<(), InstallError> {
    bind_all("USB", BOOTLOADER)
}

/// Selects `WinUSB` for each connected device with the given hardware identifier.
fn bind_all(enumerator: &str, hardware_id: &str) -> Result<(), InstallError> {
    let set = DeviceSet::connected(enumerator)?;
    let mut found = false;
    for index in 0.. {
        let Some(mut device) = set.device(index) else {
            break;
        };
        let ids = set.hardware_ids(&device);
        if ids.iter().any(|id| id.eq_ignore_ascii_case(hardware_id)) {
            set.bind(&mut device)?;
            found = true;
        }
    }
    if found {
        Ok(())
    } else {
        Err(InstallError::NoDevice)
    }
}

/// A list of devices from Windows.
struct DeviceSet(HDEVINFO);

impl Drop for DeviceSet {
    fn drop(&mut self) {
        // SAFETY: we own the list and do not use it again.
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

impl DeviceSet {
    fn connected(enumerator: &str) -> Result<Self, InstallError> {
        let enumerator = wide(enumerator.as_ref());
        // SAFETY: the text ends with a zero. The other pointers can be null.
        let set = unsafe {
            SetupDiGetClassDevsW(
                ptr::null(),
                enumerator.as_ptr(),
                ptr::null_mut(),
                DIGCF_ALLCLASSES | DIGCF_PRESENT,
            )
        };
        if set == INVALID_HANDLE_VALUE as HDEVINFO {
            return Err(InstallError::last("SetupDiGetClassDevs"));
        }
        Ok(Self(set))
    }

    fn device(&self, index: u32) -> Option<SP_DEVINFO_DATA> {
        let mut device = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        // SAFETY: the list is open, and the size in `device` is correct.
        let found = unsafe { SetupDiEnumDeviceInfo(self.0, index, &raw mut device) };
        (found != 0).then_some(device)
    }

    fn hardware_ids(&self, device: &SP_DEVINFO_DATA) -> Vec<String> {
        let mut buffer = [0_u16; 1024];
        // SAFETY: the buffer has the given size in bytes. The unused results can be null.
        let read = unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                self.0,
                device,
                SPDRP_HARDWAREID,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                size_of_val(&buffer) as u32,
                ptr::null_mut(),
            )
        };
        if read == 0 {
            Vec::new()
        } else {
            texts(&buffer)
        }
    }

    /// Selects `WinUSB` for one device and starts the device again.
    fn bind(&self, device: &mut SP_DEVINFO_DATA) -> Result<(), InstallError> {
        self.set_class(device)?;
        self.offer_only_winusb(device)?;
        let mut driver = self.winusb_driver(device)?;
        // SAFETY: `driver` comes from the driver list of this device.
        if unsafe { SetupDiSetSelectedDriverW(self.0, device, &raw mut driver) } == 0 {
            return Err(InstallError::last("SetupDiSetSelectedDriver"));
        }
        // SAFETY: the driver is selected. The window can be null, and so can the
        // place for the restart flag.
        let installed = unsafe {
            DiInstallDevice(
                ptr::null_mut(),
                self.0,
                device,
                &raw const driver,
                0,
                ptr::null_mut(),
            )
        };
        if installed == 0 {
            return Err(InstallError::last("DiInstallDevice"));
        }
        self.set_interface(device)?;
        // WinUSB reads the interface identifier only when the device starts.
        // SAFETY: the device is in the list.
        if unsafe { SetupDiRestartDevices(self.0, device) } == 0 {
            return Err(InstallError::last("SetupDiRestartDevices"));
        }
        Ok(())
    }

    /// Gives the class of `WinUSB` to the device. Windows offers only the drivers that
    /// have the same class as the device. Thus a device that got a class from a
    /// different driver has no `WinUSB` in its list.
    fn set_class(&self, device: &mut SP_DEVINFO_DATA) -> Result<(), InstallError> {
        let class = wide(WINUSB_CLASS.as_ref());
        // SAFETY: the device is in the list, and the size of the text is in bytes.
        let changed = unsafe {
            SetupDiSetDeviceRegistryPropertyW(
                self.0,
                device,
                SPDRP_CLASSGUID,
                class.as_ptr().cast(),
                size_of_val(class.as_slice()) as u32,
            )
        };
        if changed == 0 {
            return Err(InstallError::last("SetupDiSetDeviceRegistryProperty"));
        }
        Ok(())
    }

    /// Makes a driver list for the device that has only the drivers in `winusb.inf`.
    fn offer_only_winusb(&self, device: &mut SP_DEVINFO_DATA) -> Result<(), InstallError> {
        let mut params = SP_DEVINSTALL_PARAMS_W {
            cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
            ..Default::default()
        };
        // SAFETY: the device is in the list, and the size in `params` is correct.
        if unsafe { SetupDiGetDeviceInstallParamsW(self.0, device, &raw mut params) } == 0 {
            return Err(InstallError::last("SetupDiGetDeviceInstallParams"));
        }
        params.Flags |= DI_ENUMSINGLEINF;
        params.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
        let windows = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let inf = wide(
            [windows.as_os_str(), OsStr::new(r"\INF\winusb.inf")]
                .join(OsStr::new(""))
                .as_os_str(),
        );
        // The last element stays zero, also if the path is too long.
        let space = params.DriverPath.len() - 1;
        for (place, unit) in params.DriverPath[..space].iter_mut().zip(inf) {
            *place = unit;
        }
        // SAFETY: the same as above.
        if unsafe { SetupDiSetDeviceInstallParamsW(self.0, device, &raw const params) } == 0 {
            return Err(InstallError::last("SetupDiSetDeviceInstallParams"));
        }
        // SAFETY: the device is in the list.
        if unsafe { SetupDiBuildDriverInfoList(self.0, device, SPDIT_CLASSDRIVER) } == 0 {
            return Err(InstallError::last("SetupDiBuildDriverInfoList"));
        }
        Ok(())
    }

    /// Finds the driver for all types of devices. Its name depends on the language
    /// of Windows, but its identifier does not.
    fn winusb_driver(
        &self,
        device: &SP_DEVINFO_DATA,
    ) -> Result<SP_DRVINFO_DATA_V2_W, InstallError> {
        for index in 0.. {
            let mut driver = SP_DRVINFO_DATA_V2_W {
                cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
                ..Default::default()
            };
            // SAFETY: the device has a driver list, and the size in `driver` is correct.
            let found = unsafe {
                SetupDiEnumDriverInfoW(self.0, device, SPDIT_CLASSDRIVER, index, &raw mut driver)
            };
            if found == 0 {
                break;
            }
            let ids = self.driver_ids(device, &driver)?;
            if ids.iter().any(|id| id.eq_ignore_ascii_case(WINUSB_ID)) {
                return Ok(driver);
            }
        }
        Err(InstallError::NoDriver)
    }

    /// Returns the hardware identifiers and the compatible identifiers of a driver.
    fn driver_ids(
        &self,
        device: &SP_DEVINFO_DATA,
        driver: &SP_DRVINFO_DATA_V2_W,
    ) -> Result<Vec<String>, InstallError> {
        // The identifiers are after the structure. `u64` gives the correct alignment.
        let mut buffer = [0_u64; 1024];
        let detail = buffer.as_mut_ptr().cast::<SP_DRVINFO_DETAIL_DATA_W>();
        // SAFETY: the buffer is larger than the structure and has its alignment.
        unsafe { (*detail).cbSize = size_of::<SP_DRVINFO_DETAIL_DATA_W>() as u32 };
        // SAFETY: the buffer has the given size in bytes, and `driver` is from this list.
        let read = unsafe {
            SetupDiGetDriverInfoDetailW(
                self.0,
                device,
                driver,
                detail,
                size_of_val(&buffer) as u32,
                ptr::null_mut(),
            )
        };
        if read == 0 {
            let error = InstallError::last("SetupDiGetDriverInfoDetail");
            let too_long = matches!(&error, InstallError::Windows { source, .. }
                if source.raw_os_error() == Some(ERROR_INSUFFICIENT_BUFFER.cast_signed()));
            // Our driver has only a few identifiers. Thus this is a different driver.
            return if too_long { Ok(Vec::new()) } else { Err(error) };
        }
        let start = offset_of!(SP_DRVINFO_DETAIL_DATA_W, HardwareID);
        let units: Vec<u16> = buffer
            .iter()
            .flat_map(|part| part.to_ne_bytes())
            .skip(start)
            .collect::<Vec<u8>>()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_ne_bytes(*pair))
            .collect();
        // One hardware identifier, and then the list of compatible identifiers.
        Ok(texts(&units))
    }

    /// Writes the interface identifier into the "Device Parameters" of the device.
    fn set_interface(&self, device: &SP_DEVINFO_DATA) -> Result<(), InstallError> {
        // SAFETY: the device is in the list. The INF file and its section can be null.
        let key = unsafe {
            SetupDiCreateDevRegKeyW(
                self.0,
                device,
                DICS_FLAG_GLOBAL,
                0,
                DIREG_DEV,
                ptr::null(),
                ptr::null(),
            )
        };
        if key == INVALID_HANDLE_VALUE {
            return Err(InstallError::last("SetupDiCreateDevRegKey"));
        }
        let name = wide("DeviceInterfaceGUIDs".as_ref());
        // Two zeros end a list of texts.
        let mut value = wide(INTERFACE.as_ref());
        value.push(0);
        // SAFETY: the key is open, the name ends with a zero, and the size is in bytes.
        let status = unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_MULTI_SZ,
                value.as_ptr().cast(),
                size_of_val(value.as_slice()) as u32,
            )
        };
        // SAFETY: we own the key and do not use it again.
        unsafe { RegCloseKey(key) };
        if status == 0 {
            return Ok(());
        }
        Err(InstallError::Windows {
            function: "RegSetValueEx",
            source: io::Error::from_raw_os_error(status.cast_signed()),
        })
    }
}

/// Splits a list of texts. A zero ends each text, and an empty text ends the list.
fn texts(units: &[u16]) -> Vec<String> {
    units
        .split(|unit| *unit == 0)
        .take_while(|text| !text.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

#[cfg(test)]
mod tests {
    use windows_sys::{
        Win32::Devices::DeviceAndDriverInstallation::{
            DICD_GENERATE_ID, DIF_REGISTERDEVICE, DIF_REMOVE, SPDRP_SERVICE,
            SetupDiCallClassInstaller, SetupDiCreateDeviceInfoList, SetupDiCreateDeviceInfoW,
        },
        core::GUID,
    };

    use super::*;

    const TEST_ID: &str = r"USB\VID_03EB&PID_2FF4&StackKeyTest";

    /// A device without hardware. Windows removes it at the end of the test.
    struct FakeDevice(DeviceSet, SP_DEVINFO_DATA);

    impl FakeDevice {
        fn new(class: GUID) -> Self {
            // SAFETY: the pointers can be null.
            let set = unsafe { SetupDiCreateDeviceInfoList(ptr::null(), ptr::null_mut()) };
            assert_ne!(set, INVALID_HANDLE_VALUE as HDEVINFO);
            let set = DeviceSet(set);
            let mut device = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            let name = wide("StackKeyTest".as_ref());
            // SAFETY: the name ends with a zero, and the size in `device` is correct.
            let created = unsafe {
                SetupDiCreateDeviceInfoW(
                    set.0,
                    name.as_ptr(),
                    &raw const class,
                    ptr::null(),
                    ptr::null_mut(),
                    DICD_GENERATE_ID,
                    &raw mut device,
                )
            };
            assert_ne!(created, 0, "{}", io::Error::last_os_error());
            let mut ids = wide(TEST_ID.as_ref());
            ids.push(0);
            // SAFETY: the size of the list is in bytes.
            let changed = unsafe {
                SetupDiSetDeviceRegistryPropertyW(
                    set.0,
                    &raw mut device,
                    SPDRP_HARDWAREID,
                    ids.as_ptr().cast(),
                    size_of_val(ids.as_slice()) as u32,
                )
            };
            assert_ne!(changed, 0, "{}", io::Error::last_os_error());
            // SAFETY: the device is in the list.
            let registered =
                unsafe { SetupDiCallClassInstaller(DIF_REGISTERDEVICE, set.0, &raw const device) };
            assert_ne!(registered, 0, "{}", io::Error::last_os_error());
            Self(set, device)
        }

        fn service(&self) -> String {
            let mut buffer = [0_u16; 256];
            // SAFETY: the buffer has the given size in bytes.
            unsafe {
                SetupDiGetDeviceRegistryPropertyW(
                    self.0.0,
                    &raw const self.1,
                    SPDRP_SERVICE,
                    ptr::null_mut(),
                    buffer.as_mut_ptr().cast(),
                    size_of_val(&buffer) as u32,
                    ptr::null_mut(),
                )
            };
            texts(&buffer).concat()
        }
    }

    impl Drop for FakeDevice {
        fn drop(&mut self) {
            // SAFETY: the device is in the list.
            unsafe { SetupDiCallClassInstaller(DIF_REMOVE, self.0.0, &raw const self.1) };
        }
    }

    #[test]
    fn a_missing_device_is_an_error() {
        let result = bind_all("USB", r"USB\VID_0000&PID_0000&StackKeyMissing");
        assert!(matches!(result, Err(InstallError::NoDevice)), "{result:?}");
    }

    /// Selects the driver for a device of the given class.
    fn check(class: GUID) {
        let device = FakeDevice::new(class);
        assert_eq!(device.service(), "");
        let result = bind_all("ROOT", TEST_ID);
        assert!(result.is_ok(), "{result:?}");
        assert!(device.service().eq_ignore_ascii_case("WinUSB"));
    }

    #[test]
    #[ignore = "needs administrator rights and changes the devices of the computer"]
    fn windows_connects_its_own_driver() {
        // A new USB device has no class before it gets a driver.
        check(GUID::default());
        // A different driver gave its class to the device. This is the class "Ports".
        check(GUID::from_u128(0x4d36e978_e325_11ce_bfc1_08002be10318));
    }
}

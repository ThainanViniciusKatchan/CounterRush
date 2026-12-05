use std::fmt;
use crate::WindowsApiError;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn from_parts(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    pub fn parse_str(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        let stripped = if let Some(inner) = trimmed.strip_prefix('{') {
            inner.strip_suffix('}')?
        } else {
            trimmed
        };

        let parts: Vec<&str> = stripped.split('-').collect();
        if parts.len() != 5 {
            return None;
        }
        if parts[0].len() != 8
            || parts[1].len() != 4
            || parts[2].len() != 4
            || parts[3].len() != 4
            || parts[4].len() != 12
        {
            return None;
        }
        if !parts
            .iter()
            .all(|part| part.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return None;
        }

        let data1 = u32::from_str_radix(parts[0], 16).ok()?;
        let data2 = u16::from_str_radix(parts[1], 16).ok()?;
        let data3 = u16::from_str_radix(parts[2], 16).ok()?;

        let mut data4 = [0u8; 8];
        data4[0] = u8::from_str_radix(&parts[3][0..2], 16).ok()?;
        data4[1] = u8::from_str_radix(&parts[3][2..4], 16).ok()?;
        for (idx, chunk_start) in (0..12).step_by(2).enumerate() {
            data4[idx + 2] = u8::from_str_radix(&parts[4][chunk_start..chunk_start + 2], 16).ok()?;
        }

        Some(Self {
            data1,
            data2,
            data3,
            data4,
        })
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

pub const GUID_SUB_PROCESSOR: Guid = Guid::from_parts(
    0x54533251,
    0x82be,
    0x4824,
    [0x96, 0xc1, 0x47, 0xb6, 0x0b, 0x74, 0x0d, 0x00],
);

pub const GUID_PERFEPP: Guid = Guid::from_parts(
    0x36687f9e,
    0xe3a5,
    0x4dbf,
    [0xb1, 0xdc, 0x15, 0xeb, 0x38, 0x1c, 0x68, 0x63],
);

pub const GUID_PERFEPP1: Guid = Guid::from_parts(
    0x36687f9e,
    0xe3a5,
    0x4dbf,
    [0xb1, 0xdc, 0x15, 0xeb, 0x38, 0x1c, 0x68, 0x64],
);

pub const GUID_IDLEPROMOTE: Guid = Guid::from_parts(
    0x7b224883,
    0xb3cc,
    0x4d79,
    [0x81, 0x9f, 0x83, 0x74, 0x15, 0x2c, 0xbe, 0x7c],
);

pub const GUID_IDLEDEMOTE: Guid = Guid::from_parts(
    0x4b92d758,
    0x5a24,
    0x4851,
    [0xa4, 0x70, 0x81, 0x5d, 0x78, 0xae, 0xe1, 0x19],
);

pub const GUID_TYPICAL_POWER_SAVINGS: Guid = Guid::from_parts(
    0x381b4222,
    0xf694,
    0x41f0,
    [0x96, 0x85, 0xff, 0x5b, 0xb2, 0x60, 0xdf, 0x2e],
);

#[cfg(windows)]
mod imp {
    use super::{Guid, GUID_TYPICAL_POWER_SAVINGS};
    use crate::WindowsApiError;
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const ERROR_SUCCESS: u32 = 0;
    const ERROR_FILE_NOT_FOUND: u32 = 2;
    const ERROR_PATH_NOT_FOUND: u32 = 3;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const ERROR_NOT_FOUND: u32 = 1168;

    #[link(name = "powrprof")]
    extern "system" {
        fn PowerGetActiveScheme(
            user_root_power_key: *mut c_void,
            active_policy_guid: *mut *mut Guid,
        ) -> u32;

        fn PowerReadACValueIndex(
            root_power_key: *mut c_void,
            scheme_guid: *const Guid,
            sub_group_guid: *const Guid,
            setting_guid: *const Guid,
            ac_value_index: *mut u32,
        ) -> u32;

        fn PowerReadDCValueIndex(
            root_power_key: *mut c_void,
            scheme_guid: *const Guid,
            sub_group_guid: *const Guid,
            setting_guid: *const Guid,
            dc_value_index: *mut u32,
        ) -> u32;

        fn PowerWriteACValueIndex(
            root_power_key: *mut c_void,
            scheme_guid: *const Guid,
            sub_group_guid: *const Guid,
            setting_guid: *const Guid,
            ac_value_index: u32,
        ) -> u32;

        fn PowerSetActiveScheme(
            user_root_power_key: *mut c_void,
            scheme_guid: *const Guid,
        ) -> u32;

        fn PowerReadACDefaultIndex(
            root_power_key: *mut c_void,
            scheme_personality_guid: *const Guid,
            sub_group_guid: *const Guid,
            setting_guid: *const Guid,
            ac_default_index: *mut u32,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hmem: *mut c_void) -> *mut c_void;
    }

    struct LocalAllocGuard(*mut Guid);

    impl Drop for LocalAllocGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    LocalFree(self.0 as *mut c_void);
                }
            }
        }
    }

    fn is_not_found_error(code: u32) -> bool {
        matches!(
            code,
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_NOT_FOUND
        )
    }

    fn map_read_error(code: u32, op: &str, value: u32) -> Result<Option<u32>, WindowsApiError> {
        match code {
            ERROR_SUCCESS => Ok(Some(value)),
            ERROR_ACCESS_DENIED => Err(WindowsApiError::AccessDenied),
            c if is_not_found_error(c) => Ok(None),
            other => Err(WindowsApiError::ExecutionFailed(format!(
                "{op} falhou (Win32 error {other})"
            ))),
        }
    }

    fn map_write_error(code: u32, op: &str, detail: &str) -> Result<(), WindowsApiError> {
        match code {
            ERROR_SUCCESS => Ok(()),
            ERROR_ACCESS_DENIED => Err(WindowsApiError::AccessDenied),
            c if is_not_found_error(c) => Err(WindowsApiError::RegistryNotFound(detail.to_string())),
            other => Err(WindowsApiError::ExecutionFailed(format!(
                "{op} falhou (Win32 error {other})"
            ))),
        }
    }

    pub fn get_active_power_scheme() -> Result<Guid, WindowsApiError> {
        let mut active_ptr: *mut Guid = null_mut();
        let code = unsafe { PowerGetActiveScheme(null_mut(), &mut active_ptr) };
        let _guard = LocalAllocGuard(active_ptr);
        map_write_error(
            code,
            "PowerGetActiveScheme",
            "Esquema de energia ativo não encontrado",
        )?;
        if active_ptr.is_null() {
            return Err(WindowsApiError::ExecutionFailed(
                "PowerGetActiveScheme retornou ponteiro nulo".to_string(),
            ));
        }
        Ok(unsafe { *active_ptr })
    }

    pub fn read_ac_value_index(
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        let mut value: u32 = 0;
        let code = unsafe {
            PowerReadACValueIndex(
                null_mut(),
                scheme as *const Guid,
                subgroup as *const Guid,
                setting as *const Guid,
                &mut value,
            )
        };
        map_read_error(code, "PowerReadACValueIndex", value)
    }

    pub fn read_dc_value_index(
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        let mut value: u32 = 0;
        let code = unsafe {
            PowerReadDCValueIndex(
                null_mut(),
                scheme as *const Guid,
                subgroup as *const Guid,
                setting as *const Guid,
                &mut value,
            )
        };
        map_read_error(code, "PowerReadDCValueIndex", value)
    }

    pub fn write_ac_value_index(
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
        value: u32,
    ) -> Result<(), WindowsApiError> {
        let code = unsafe {
            PowerWriteACValueIndex(
                null_mut(),
                scheme as *const Guid,
                subgroup as *const Guid,
                setting as *const Guid,
                value,
            )
        };
        map_write_error(
            code,
            "PowerWriteACValueIndex",
            &format!("Configuração de energia {} ({}) não encontrada", setting, subgroup),
        )
    }

    pub fn set_active_power_scheme(scheme: &Guid) -> Result<(), WindowsApiError> {
        let code = unsafe { PowerSetActiveScheme(null_mut(), scheme as *const Guid) };
        map_write_error(
            code,
            "PowerSetActiveScheme",
            &format!("Esquema de energia {} não encontrado", scheme),
        )
    }

    pub fn read_ac_default_index(
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        let mut value: u32 = 0;
        let code = unsafe {
            PowerReadACDefaultIndex(
                null_mut(),
                scheme as *const Guid,
                subgroup as *const Guid,
                setting as *const Guid,
                &mut value,
            )
        };
        if let Some(found) = map_read_error(code, "PowerReadACDefaultIndex", value)? {
            return Ok(Some(found));
        }

        if scheme != &GUID_TYPICAL_POWER_SAVINGS {
            let mut fallback_val: u32 = 0;
            let fallback_code = unsafe {
                PowerReadACDefaultIndex(
                    null_mut(),
                    &GUID_TYPICAL_POWER_SAVINGS as *const Guid,
                    subgroup as *const Guid,
                    setting as *const Guid,
                    &mut fallback_val,
                )
            };
            return map_read_error(fallback_code, "PowerReadACDefaultIndex", fallback_val);
        }

        Ok(None)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Guid;
    use crate::WindowsApiError;

    pub fn get_active_power_scheme() -> Result<Guid, WindowsApiError> {
        Err(WindowsApiError::ExecutionFailed(
            "PowrProf disponível apenas no Windows".to_string(),
        ))
    }

    pub fn read_ac_value_index(
        _scheme: &Guid,
        _subgroup: &Guid,
        _setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        Err(WindowsApiError::ExecutionFailed(
            "PowrProf disponível apenas no Windows".to_string(),
        ))
    }

    pub fn read_dc_value_index(
        _scheme: &Guid,
        _subgroup: &Guid,
        _setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        Err(WindowsApiError::ExecutionFailed(
            "PowrProf disponível apenas no Windows".to_string(),
        ))
    }

    pub fn write_ac_value_index(
        _scheme: &Guid,
        _subgroup: &Guid,
        _setting: &Guid,
        _value: u32,
    ) -> Result<(), WindowsApiError> {
        Err(WindowsApiError::ExecutionFailed(
            "PowrProf disponível apenas no Windows".to_string(),
        ))
    }

    pub fn set_active_power_scheme(_scheme: &Guid) -> Result<(), WindowsApiError> {
        Err(WindowsApiError::ExecutionFailed(
            "PowrProf disponível apenas no Windows".to_string(),
        ))
    }

    pub fn read_ac_default_index(
        _scheme: &Guid,
        _subgroup: &Guid,
        _setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        Err(WindowsApiError::ExecutionFailed(
            "PowrProf disponível apenas no Windows".to_string(),
        ))
    }
}

pub fn get_active_power_scheme() -> Result<Guid, WindowsApiError> {
    imp::get_active_power_scheme()
}

pub fn read_ac_value_index(
    scheme: &Guid,
    subgroup: &Guid,
    setting: &Guid,
) -> Result<Option<u32>, WindowsApiError> {
    imp::read_ac_value_index(scheme, subgroup, setting)
}

pub fn read_dc_value_index(
    scheme: &Guid,
    subgroup: &Guid,
    setting: &Guid,
) -> Result<Option<u32>, WindowsApiError> {
    imp::read_dc_value_index(scheme, subgroup, setting)
}

pub fn write_ac_value_index(
    scheme: &Guid,
    subgroup: &Guid,
    setting: &Guid,
    value: u32,
) -> Result<(), WindowsApiError> {
    imp::write_ac_value_index(scheme, subgroup, setting, value)
}

pub fn set_active_power_scheme(scheme: &Guid) -> Result<(), WindowsApiError> {
    imp::set_active_power_scheme(scheme)
}

pub fn read_ac_default_index(
    scheme: &Guid,
    subgroup: &Guid,
    setting: &Guid,
) -> Result<Option<u32>, WindowsApiError> {
    imp::read_ac_default_index(scheme, subgroup, setting)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guid_parse_display_roundtrip_and_byte_layout() {
        let cases = [
            ("54533251-82be-4824-96c1-47b60b740d00", GUID_SUB_PROCESSOR),
            ("36687f9e-e3a5-4dbf-b1dc-15eb381c6863", GUID_PERFEPP),
            ("36687f9e-e3a5-4dbf-b1dc-15eb381c6864", GUID_PERFEPP1),
            ("7b224883-b3cc-4d79-819f-8374152cbe7c", GUID_IDLEPROMOTE),
            ("4b92d758-5a24-4851-a470-815d78aee119", GUID_IDLEDEMOTE),
            ("381b4222-f694-41f0-9685-ff5bb260df2e", GUID_TYPICAL_POWER_SAVINGS),
        ];

        assert_eq!(std::mem::size_of::<Guid>(), 16);

        for (raw, expected) in cases {
            let parsed = Guid::parse_str(raw).expect("GUID válido deveria ser parseado");
            assert_eq!(parsed, expected);
            assert_eq!(parsed.to_string(), raw);

            let with_braces = format!("  {{{}}}  ", raw.to_ascii_uppercase());
            let parsed_braced = Guid::parse_str(&with_braces).expect("GUID com chaves deveria ser parseado");
            assert_eq!(parsed_braced, expected);
            assert_eq!(parsed_braced.to_string(), raw);
        }

        assert!(Guid::parse_str("").is_none());
        assert!(Guid::parse_str("{54533251-82be-4824-96c1-47b60b740d00").is_none());
        assert!(Guid::parse_str("54533251-82be-4824-96c1-47b60b740d00}").is_none());
        assert!(Guid::parse_str("+4533251-82be-4824-96c1-47b60b740d00").is_none());
        assert!(Guid::parse_str("54533251-82be-4824-96c1-47b60b740d0z").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn test_win32_read_active_scheme_and_cpu_power_indices() {
        let scheme = get_active_power_scheme().expect("Deveria obter esquema de energia ativo");

        let perf_epp_ac = read_ac_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP)
            .expect("Leitura AC de PERFEPP não deveria falhar");
        let perf_epp_dc = read_dc_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP)
            .expect("Leitura DC de PERFEPP não deveria falhar");
        assert!(perf_epp_ac.is_some());
        assert!(perf_epp_dc.is_some());

        let _ = read_ac_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP1)
            .expect("Leitura AC de PERFEPP1 não deveria falhar quando ausente");
        let _ = read_dc_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP1)
            .expect("Leitura DC de PERFEPP1 não deveria falhar quando ausente");

        let idle_promote_ac = read_ac_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEPROMOTE)
            .expect("Leitura AC de IDLEPROMOTE não deveria falhar");
        let idle_promote_dc = read_dc_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEPROMOTE)
            .expect("Leitura DC de IDLEPROMOTE não deveria falhar");
        assert!(idle_promote_ac.is_some());
        assert!(idle_promote_dc.is_some());

        let idle_demote_ac = read_ac_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEDEMOTE)
            .expect("Leitura AC de IDLEDEMOTE não deveria falhar");
        let idle_demote_dc = read_dc_value_index(&scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEDEMOTE)
            .expect("Leitura DC de IDLEDEMOTE não deveria falhar");
        assert!(idle_demote_ac.is_some());
        assert!(idle_demote_dc.is_some());
    }
}

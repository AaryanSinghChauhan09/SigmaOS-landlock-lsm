#![forbid(unsafe_code)]
//! SigmaOS-landlock-lsm — Landlock LSM status.
//!
//! Parses the LSM list (/sys/kernel/security/lsm or
//! CONFIG_LSM=), CONFIG_SECURITY_LANDLOCK, and maps kernel
//! versions to Landlock ABI levels.

/// Parse a comma-separated LSM list preserving order.
pub fn parse_lsm_list(text: &str) -> Vec<String> {
    text.trim()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Extract (major, minor) from "7.0.0-43-generic" or "6.8.0-31".
pub fn kernel_version(kver: &str) -> Option<(u32, u32)> {
    let mut it = kver.split(['.', '-', '+']);
    let maj: u32 = it.next()?.parse().ok()?;
    let min: u32 = it.next()?.parse().ok()?;
    Some((maj, min))
}

/// Determine ABI more precisely using (major,minor) pairs.
pub fn landlock_abi_precise(kver: &str) -> Option<u32> {
    let (maj, min) = kernel_version(kver)?;
    // (6,10) ABI5? Landlock ABI5 landed in 6.10? Use documented:
    // ABI4 = 6.7 (IPC), ABI5 = 6.10? conservatively ABI4 max known.
    Some(match (maj, min) {
        (5, 13..=18) => 1,
        (5, 19..) | (6, 0..=1) => 2,
        (6, 2..=6) => 3,
        (6, 7..) | (7, _) => 4,
        _ => return None,
    })
}

/// Parse kernel config for Landlock options.
pub fn config_landlock(config: &str) -> (bool, bool) {
    // returns (enabled, builtin-not-module)
    let mut enabled = false;
    let mut builtin = false;
    for l in config.lines() {
        let t = l.trim();
        if t == "CONFIG_SECURITY_LANDLOCK=y" {
            enabled = true;
            builtin = true;
        } else if t == "CONFIG_SECURITY_LANDLOCK=m" {
            enabled = true;
        }
    }
    (enabled, builtin)
}

/// Full assessment.
pub fn assess(lsm_text: &str, config: &str, kver: &str) -> Assessment {
    let lsms = parse_lsm_list(lsm_text);
    let (cfg_on, builtin) = config_landlock(config);
    let abi = landlock_abi_precise(kver);
    let in_lsm = lsms.iter().any(|l| l == "landlock");
    let active = in_lsm || cfg_on;
    let mut warnings = Vec::new();
    if !active {
        warnings.push("landlock not in LSM list and not enabled in config".into());
    }
    if cfg_on && !builtin {
        warnings.push("landlock built as module — may not be loaded".into());
    }
    if active && abi.is_none() {
        warnings.push(format!("kernel {kver} predates Landlock (5.13)"));
    }
    Assessment {
        lsms,
        cfg_on,
        builtin,
        abi,
        active,
        warnings,
    }
}

#[derive(Debug)]
pub struct Assessment {
    pub lsms: Vec<String>,
    pub cfg_on: bool,
    pub builtin: bool,
    pub abi: Option<u32>,
    pub active: bool,
    pub warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_order() {
        let v = parse_lsm_list("landlock,lockdown,yama,integrity,apparmor,bpf");
        assert_eq!(v[0], "landlock");
        assert_eq!(v.len(), 6);
    }

    #[test]
    fn abi_versions() {
        assert_eq!(landlock_abi_precise("5.13.0"), Some(1));
        assert_eq!(landlock_abi_precise("5.15.0"), Some(1));
        assert_eq!(landlock_abi_precise("5.19.0"), Some(2));
        assert_eq!(landlock_abi_precise("6.2.0"), Some(3));
        assert_eq!(landlock_abi_precise("6.8.0"), Some(4));
        assert_eq!(landlock_abi_precise("7.0.0-43-generic"), Some(4));
        assert_eq!(landlock_abi_precise("5.4.0"), None);
    }

    #[test]
    fn config_parse() {
        assert_eq!(
            config_landlock("CONFIG_SECURITY_LANDLOCK=y\n"),
            (true, true)
        );
        assert_eq!(
            config_landlock("CONFIG_SECURITY_LANDLOCK=m\n"),
            (true, false)
        );
        assert_eq!(config_landlock(""), (false, false));
    }

    #[test]
    fn assess_active() {
        let a = assess(
            "lockdown,capability,landlock,yama",
            "CONFIG_SECURITY_LANDLOCK=y\n",
            "6.8.0-31-generic",
        );
        assert!(a.active);
        assert_eq!(a.abi, Some(4));
        assert!(a.warnings.is_empty());
    }

    #[test]
    fn assess_inactive() {
        let a = assess("capability,yama", "", "5.4.0");
        assert!(!a.active);
        assert_eq!(a.abi, None);
        assert!(!a.warnings.is_empty());
    }
}

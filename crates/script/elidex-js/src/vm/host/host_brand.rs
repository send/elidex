//! The two conversions between an interface and the number an object holds for it.

use std::num::NonZeroU16;

use elidex_plugin::PlatformInterface;

use super::super::value::HostBrand;

/// The position of `interface` in [`PlatformInterface::ALL`] plus one.
pub(in crate::vm) const fn brand_of(interface: PlatformInterface) -> HostBrand {
    match NonZeroU16::new(interface as u16 + 1) {
        Some(number) => HostBrand::new(number),
        None => unreachable!(),
    }
}

/// The interface that `brand` was made from.
pub(in crate::vm) const fn interface_of(brand: HostBrand) -> PlatformInterface {
    PlatformInterface::ALL[brand.number().get() as usize - 1]
}

#[cfg(test)]
mod tests {
    use super::{brand_of, interface_of, PlatformInterface};

    #[test]
    fn a_brand_gives_its_interface_back() {
        for (position, &interface) in PlatformInterface::ALL.iter().enumerate() {
            let brand = brand_of(interface);
            assert_eq!(usize::from(brand.number().get()), position + 1);
            assert_eq!(interface_of(brand), interface);
        }
    }
}

//! Primeiro setor do volume.

use crate::{
    NtfsError,
    bytes::{slice, u8_at, u16_at, u64_at},
};

#[cfg(test)]
mod tests;

/// O que o primeiro setor diz sobre o volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boot {
    /// Bytes por setor.
    pub sector_size: u32,
    /// Bytes por cluster, a menor porção de disco que um arquivo ocupa.
    pub cluster_size: u32,
    /// Bytes por registro da MFT.
    pub record_size: u32,
    /// Tamanho do volume em bytes.
    pub volume_size: u64,
    /// Posição da MFT, em bytes a partir do início do volume.
    pub mft_offset: u64,
}

impl Boot {
    /// Interpreta o primeiro setor do volume.
    ///
    /// # Errors
    ///
    /// Falha se o volume não for NTFS ou se um campo for impossível.
    pub fn parse(sector: &[u8]) -> Result<Self, NtfsError> {
        if slice(sector, 3, 8) != Some(b"NTFS    ") {
            return Err(NtfsError::NotNtfs);
        }
        let short = || NtfsError::Boot("setor incompleto");
        let sector_size = u32::from(u16_at(sector, 11).ok_or_else(short)?);
        if !sector_size.is_power_of_two() || !(512..=4096).contains(&sector_size) {
            return Err(NtfsError::Boot("bytes por setor"));
        }

        // Até 128, é a quantidade de setores. Acima disso, um expoente
        // negativo, usado em clusters de mais de 64 KB.
        let sectors = match u8_at(sector, 13).ok_or_else(short)? {
            count @ 0..=128 => u32::from(count),
            exponent => 1u32.checked_shl(256 - u32::from(exponent)).unwrap_or(0),
        };
        let cluster_size = sectors
            .checked_mul(sector_size)
            .filter(|size| size.is_power_of_two() && *size <= 2 << 20)
            .ok_or(NtfsError::Boot("setores por cluster"))?;

        // Positivo, é a quantidade de clusters. Negativo, o expoente do
        // tamanho em bytes.
        let record_size = match u8_at(sector, 64).ok_or_else(short)?.cast_signed() {
            clusters @ 1.. => cluster_size.checked_mul(u32::from(clusters.unsigned_abs())),
            exponent => 1u32.checked_shl(u32::from(exponent.unsigned_abs())),
        }
        .filter(|size| matches!(size, 1024 | 2048 | 4096))
        .ok_or(NtfsError::Boot("tamanho do registro"))?;

        let volume_size = u64_at(sector, 40)
            .ok_or_else(short)?
            .checked_mul(u64::from(sector_size))
            .filter(|&size| size > 0)
            .ok_or(NtfsError::Boot("tamanho do volume"))?;
        let mft_offset = u64_at(sector, 48)
            .ok_or_else(short)?
            .checked_mul(u64::from(cluster_size))
            .filter(|offset| (1..volume_size).contains(offset))
            .ok_or(NtfsError::Boot("posição da MFT"))?;
        Ok(Self {
            sector_size,
            cluster_size,
            record_size,
            volume_size,
            mft_offset,
        })
    }
}

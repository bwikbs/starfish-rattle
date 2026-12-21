#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// 폭이나 높이가 0.
    EmptyImage,
    /// `rgba.len() != width * height * 4` (곱이 넘치는 경우 포함).
    SizeMismatch,
}

/// 8비트 RGBA(미리 곱하지 않은 값, 행 우선) → PNG 파일 바이트.
/// 색 유형 6, 비트 깊이 8, 인터레이스 없음, 행마다 필터 0, zlib stored 블록(압축 없음).
/// 같은 입력에는 항상 같은 바이트를 낸다.
pub fn encode_rgba8(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, EncodeError> { todo!() }

/// PNG 청크용 CRC-32 (IEEE 802.3, 반사, 초기값·최종 XOR 0xFFFF_FFFF).
pub fn crc32(bytes: &[u8]) -> u32 { todo!() }

/// zlib용 Adler-32.
pub fn adler32(bytes: &[u8]) -> u32 { todo!() }

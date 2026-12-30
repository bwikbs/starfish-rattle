mod common;
mod gpos;
mod gsub;

/// `cluster`는 원문에서 그 글리프가 시작하는 바이트 오프셋.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphInfo { pub glyph_id: u16, pub cluster: u32 }

/// 글꼴 단위. `x_offset`은 오른쪽이 +, `y_offset`은 위쪽이 +.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlyphPosition { pub x_advance: i32, pub x_offset: i32, pub y_offset: i32 }

/// GSUB 치환을 제자리에서 적용한다. M1: 스크립트 `latn`(없으면 `DFLT`)의 기본 LangSys,
/// 기능 `liga`, LookupType 4(합자)와 7(Extension → 4). 합자의 `cluster`는 첫 구성 글리프의 것.
/// 깨졌거나 지원하지 않는 표는 건너뛴다(panic 하지 않는다).
/// `is_long` is for a text so long that only the steps that real fonts take can be had for each word.
pub fn substitute(gsub: &[u8], glyphs: &mut Vec<GlyphInfo>, is_long: bool) {
    gsub::substitute(gsub, glyphs, is_long);
}

/// GPOS 위치 조정을 `positions`에 더한다(`positions.len() == glyphs.len()`, 호출 전에 `hmtx` advance로 채워 둔다).
/// M1: `latn`/`DFLT` 기본 LangSys, 기능 `kern`, LookupType 2(쌍 조정 format 1·2)와 9(Extension → 2).
/// 길이가 다르거나 표가 깨졌으면 아무것도 하지 않는다.
pub fn position(gpos: &[u8], glyphs: &[GlyphInfo], positions: &mut [GlyphPosition], is_long: bool) {
    gpos::position(gpos, glyphs, positions, is_long);
}

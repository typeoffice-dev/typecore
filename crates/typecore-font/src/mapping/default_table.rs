//! The default font mapping table.

use super::*;

/// PPTX font name → OSS replacement font name table.
///
/// Stored as a `BTreeMap` so iteration is deterministic.
pub type FontMapping = BTreeMap<String, String>;

/// The default mapping table, the single source of truth.
///
/// Both [`default_font_mapping`] and consumer test assertions read
/// from this slice, so adding / removing an entry in one place keeps
/// every consumer in sync.
///
/// Two later steps of the font chain name these targets too, and
/// neither holds a second copy of them. The metrics fallback
/// ([`crate::candidates::ChainStep::MetricsFallback`]) maps through this
/// table itself, whatever table the chain was built with, so a caller
/// that empties or overrides the table still reaches a built-in target
/// there. The static metric siblings
/// ([`crate::candidates::ChainStep::Siblings`]) rank the metric
/// catalogue by proportion within the source's script and letterform,
/// and land on a target where it is a metric clone or the one Noto face
/// of its script and style, and on another face where the catalogue
/// holds a closer one.
#[allow(clippy::too_many_lines)] // Flat mapping data: splitting hurts grep
pub const DEFAULT_FONT_MAPPING: &[(&str, &str)] = &[
    // ============================================================
    // Latin - Microsoft Core → metric-compatible faces of the app set.
    // Each pair has the same advance widths, except Consolas, which
    // has no metric clone and takes the set's monospace face.
    // ============================================================
    ("Calibri", "Carlito"),
    ("Calibri Light", "Carlito"),
    ("Arial", "Liberation Sans"),
    ("Helvetica", "Liberation Sans"),
    ("Arimo", "Liberation Sans"),
    ("Times", "Liberation Serif"),
    ("Times New Roman", "Liberation Serif"),
    ("Tinos", "Liberation Serif"),
    ("Courier", "Liberation Mono"),
    ("Courier New", "Liberation Mono"),
    ("Cousine", "Liberation Mono"),
    ("Consolas", "Liberation Mono"),
    ("Cambria", "Caladea"),
    ("Segoe UI", "Selawik"),
    ("Cambria Math", "STIX Two Math"),
    // Aptos has no metric clone. Arial is the default it replaced and
    // what LibreOffice draws it in; the corpus reads a deck set in Aptos
    // closer to that page in Arial than in the platform's sans
    // (`SlideGlance/slideglance:testing/corpus/sweeps/f15-four-families.md`, `aptos-arial`).
    // Not metric-compatible: a line set in Aptos wraps where Arial
    // wraps it, which is the reading the sweep took, not a guarantee.
    ("Aptos", "Liberation Sans"),
    ("Aptos Display", "Liberation Sans"),
    // ============================================================
    // Complex scripts - the faces a PowerPoint theme declares for
    // Arabic, Hebrew, Devanagari and Thai → the app set's Noto face
    // of that script.
    // ============================================================
    ("Arabic Typesetting", "Noto Sans Arabic"),
    ("Simplified Arabic", "Noto Sans Arabic"),
    ("Traditional Arabic", "Noto Sans Arabic"),
    ("Sakkal Majalla", "Noto Sans Arabic"),
    ("Andalus", "Noto Sans Arabic"),
    ("Aldhabi", "Noto Sans Arabic"),
    ("Urdu Typesetting", "Noto Sans Arabic"),
    ("David", "Noto Sans Hebrew"),
    ("Miriam", "Noto Sans Hebrew"),
    ("Miriam Fixed", "Noto Sans Hebrew"),
    ("FrankRuehl", "Noto Sans Hebrew"),
    ("Gisha", "Noto Sans Hebrew"),
    ("Levenim MT", "Noto Sans Hebrew"),
    ("Narkisim", "Noto Sans Hebrew"),
    ("Aharoni", "Noto Sans Hebrew"),
    ("Rod", "Noto Sans Hebrew"),
    ("Mangal", "Noto Sans Devanagari"),
    ("Nirmala UI", "Noto Sans Devanagari"),
    ("Kokila", "Noto Sans Devanagari"),
    ("Aparajita", "Noto Sans Devanagari"),
    ("Utsaah", "Noto Sans Devanagari"),
    ("Sanskrit Text", "Noto Sans Devanagari"),
    ("Angsana New", "Noto Sans Thai"),
    ("AngsanaUPC", "Noto Sans Thai"),
    ("Browallia New", "Noto Sans Thai"),
    ("BrowalliaUPC", "Noto Sans Thai"),
    ("Cordia New", "Noto Sans Thai"),
    ("CordiaUPC", "Noto Sans Thai"),
    ("DilleniaUPC", "Noto Sans Thai"),
    ("EucrosiaUPC", "Noto Sans Thai"),
    ("FreesiaUPC", "Noto Sans Thai"),
    ("IrisUPC", "Noto Sans Thai"),
    ("JasmineUPC", "Noto Sans Thai"),
    ("KodchiangUPC", "Noto Sans Thai"),
    ("LilyUPC", "Noto Sans Thai"),
    ("Leelawadee", "Noto Sans Thai"),
    ("Leelawadee UI", "Noto Sans Thai"),
    // ============================================================
    // Japanese - sans-serif (gothic) → Noto Sans JP
    // ============================================================
    // Microsoft
    ("MS Gothic", "Noto Sans JP"),
    ("MS ゴシック", "Noto Sans JP"),
    ("MS PGothic", "Noto Sans JP"),
    ("MS Pゴシック", "Noto Sans JP"),
    ("MS UI Gothic", "Noto Sans JP"),
    ("Meiryo", "Noto Sans JP"),
    ("Meiryo UI", "Noto Sans JP"),
    ("メイリオ", "Noto Sans JP"),
    ("Yu Gothic", "Noto Sans JP"),
    ("Yu Gothic UI", "Noto Sans JP"),
    ("Yu Gothic Medium", "Noto Sans JP"),
    ("游ゴシック", "Noto Sans JP"),
    ("游ゴシック Medium", "Noto Sans JP"),
    ("HG創英角ｺﾞｼｯｸUB", "Noto Sans JP"),
    ("HGS創英角ｺﾞｼｯｸUB", "Noto Sans JP"),
    ("HGP創英角ｺﾞｼｯｸUB", "Noto Sans JP"),
    ("HG丸ｺﾞｼｯｸM-PRO", "Noto Sans JP"),
    // Apple / macOS
    ("Hiragino Sans", "Noto Sans JP"),
    ("Hiragino Kaku Gothic Pro", "Noto Sans JP"),
    ("Hiragino Kaku Gothic ProN", "Noto Sans JP"),
    ("Hiragino Kaku Gothic Std", "Noto Sans JP"),
    ("Hiragino Kaku Gothic StdN", "Noto Sans JP"),
    ("Hiragino Maru Gothic Pro", "Noto Sans JP"),
    ("Hiragino Maru Gothic ProN", "Noto Sans JP"),
    ("ヒラギノ角ゴ Pro", "Noto Sans JP"),
    ("ヒラギノ角ゴ ProN", "Noto Sans JP"),
    ("ヒラギノ丸ゴ Pro", "Noto Sans JP"),
    ("ヒラギノ丸ゴ ProN", "Noto Sans JP"),
    // Adobe Source Han / community
    ("Source Han Sans", "Noto Sans JP"),
    ("Source Han Sans J", "Noto Sans JP"),
    ("Source Han Sans JP", "Noto Sans JP"),
    ("Source Han Sans Japanese", "Noto Sans JP"),
    ("源ノ角ゴシック", "Noto Sans JP"),
    ("源ノ角ゴシック JP", "Noto Sans JP"),
    ("IPAGothic", "Noto Sans JP"),
    ("IPA Gothic", "Noto Sans JP"),
    ("IPAPGothic", "Noto Sans JP"),
    ("IPAexGothic", "Noto Sans JP"),
    ("M PLUS 1p", "Noto Sans JP"),
    ("M PLUS Rounded 1c", "Noto Sans JP"),
    ("Pretendard JP", "Noto Sans JP"),
    // ============================================================
    // Japanese - serif (mincho) → Noto Serif JP
    // ============================================================
    // Microsoft
    ("MS Mincho", "Noto Serif JP"),
    ("MS 明朝", "Noto Serif JP"),
    ("MS PMincho", "Noto Serif JP"),
    ("MS P明朝", "Noto Serif JP"),
    ("Yu Mincho", "Noto Serif JP"),
    ("Yu Mincho Light", "Noto Serif JP"),
    ("Yu Mincho Demibold", "Noto Serif JP"),
    ("游明朝", "Noto Serif JP"),
    ("游明朝 Light", "Noto Serif JP"),
    ("游明朝 Demibold", "Noto Serif JP"),
    ("HG明朝B", "Noto Serif JP"),
    ("HGS明朝B", "Noto Serif JP"),
    ("HGP明朝B", "Noto Serif JP"),
    ("HG明朝E", "Noto Serif JP"),
    // Apple / macOS
    ("Hiragino Mincho Pro", "Noto Serif JP"),
    ("Hiragino Mincho ProN", "Noto Serif JP"),
    ("Hiragino Mincho Std", "Noto Serif JP"),
    ("Hiragino Mincho StdN", "Noto Serif JP"),
    ("ヒラギノ明朝 Pro", "Noto Serif JP"),
    ("ヒラギノ明朝 ProN", "Noto Serif JP"),
    // Adobe Source Han / community
    ("Source Han Serif", "Noto Serif JP"),
    ("Source Han Serif J", "Noto Serif JP"),
    ("Source Han Serif JP", "Noto Serif JP"),
    ("Source Han Serif Japanese", "Noto Serif JP"),
    ("源ノ明朝", "Noto Serif JP"),
    ("源ノ明朝 JP", "Noto Serif JP"),
    ("IPAMincho", "Noto Serif JP"),
    ("IPA Mincho", "Noto Serif JP"),
    ("IPAPMincho", "Noto Serif JP"),
    ("IPAexMincho", "Noto Serif JP"),
    // ============================================================
    // Korean - sans-serif (gothic) → Noto Sans KR
    // ============================================================
    // Microsoft
    ("Malgun Gothic", "Noto Sans KR"),
    ("MalgunGothic", "Noto Sans KR"),
    ("맑은 고딕", "Noto Sans KR"),
    ("맑은고딕", "Noto Sans KR"),
    // Apple / macOS
    ("Apple SD Gothic Neo", "Noto Sans KR"),
    ("AppleSDGothicNeo", "Noto Sans KR"),
    ("Apple Gothic", "Noto Sans KR"),
    ("AppleGothic", "Noto Sans KR"),
    ("애플고딕", "Noto Sans KR"),
    // System legacy
    ("Dotum", "Noto Sans KR"),
    ("DotumChe", "Noto Sans KR"),
    ("돋움", "Noto Sans KR"),
    ("돋움체", "Noto Sans KR"),
    ("Gulim", "Noto Sans KR"),
    ("GulimChe", "Noto Sans KR"),
    ("굴림", "Noto Sans KR"),
    ("굴림체", "Noto Sans KR"),
    // Naver Nanum
    ("NanumGothic", "Noto Sans KR"),
    ("Nanum Gothic", "Noto Sans KR"),
    ("나눔고딕", "Noto Sans KR"),
    ("NanumBarunGothic", "Noto Sans KR"),
    ("Nanum Barun Gothic", "Noto Sans KR"),
    ("나눔바른고딕", "Noto Sans KR"),
    ("NanumSquare", "Noto Sans KR"),
    ("Nanum Square", "Noto Sans KR"),
    ("나눔스퀘어", "Noto Sans KR"),
    ("NanumSquareRound", "Noto Sans KR"),
    ("나눔스퀘어라운드", "Noto Sans KR"),
    ("NanumGothicCoding", "Noto Sans KR"),
    ("나눔고딕코딩", "Noto Sans KR"),
    // Adobe Source Han / community
    ("Source Han Sans K", "Noto Sans KR"),
    ("Source Han Sans KR", "Noto Sans KR"),
    ("Source Han Sans Korean", "Noto Sans KR"),
    ("본고딕", "Noto Sans KR"),
    ("Pretendard", "Noto Sans KR"),
    ("Pretendard Variable", "Noto Sans KR"),
    ("Spoqa Han Sans", "Noto Sans KR"),
    ("Spoqa Han Sans Neo", "Noto Sans KR"),
    ("KoPub Dotum", "Noto Sans KR"),
    ("KoPubDotum", "Noto Sans KR"),
    ("KoPubDotum_Pro", "Noto Sans KR"),
    ("KoPub돋움체", "Noto Sans KR"),
    ("함초롬돋움", "Noto Sans KR"),
    ("HCR Dotum", "Noto Sans KR"),
    // Hanyang (HY) - gothic
    ("HY견고딕", "Noto Sans KR"),
    ("HYGothic", "Noto Sans KR"),
    ("HY GoThic", "Noto Sans KR"),
    ("HY중고딕", "Noto Sans KR"),
    ("HY헤드라인M", "Noto Sans KR"),
    ("HYHeadLineM", "Noto Sans KR"),
    ("HY그래픽M", "Noto Sans KR"),
    ("HYGraphic-Medium", "Noto Sans KR"),
    ("HY얕은샘물M", "Noto Sans KR"),
    ("HYShortSamulM", "Noto Sans KR"),
    // ============================================================
    // Korean - serif (myeongjo / batang) → Noto Serif KR
    // ============================================================
    // Microsoft / system
    ("Batang", "Noto Serif KR"),
    ("BatangChe", "Noto Serif KR"),
    ("바탕", "Noto Serif KR"),
    ("바탕체", "Noto Serif KR"),
    ("Gungsuh", "Noto Serif KR"),
    ("GungsuhChe", "Noto Serif KR"),
    ("궁서", "Noto Serif KR"),
    ("궁서체", "Noto Serif KR"),
    // Apple / macOS
    ("AppleMyungjo", "Noto Serif KR"),
    ("Apple Myungjo", "Noto Serif KR"),
    ("애플명조", "Noto Serif KR"),
    // Naver Nanum
    ("NanumMyeongjo", "Noto Serif KR"),
    ("Nanum Myeongjo", "Noto Serif KR"),
    ("나눔명조", "Noto Serif KR"),
    // Adobe Source Han / community
    ("Source Han Serif K", "Noto Serif KR"),
    ("Source Han Serif KR", "Noto Serif KR"),
    ("Source Han Serif Korean", "Noto Serif KR"),
    ("본명조", "Noto Serif KR"),
    ("KoPub Batang", "Noto Serif KR"),
    ("KoPubBatang", "Noto Serif KR"),
    ("KoPubBatang_Pro", "Noto Serif KR"),
    ("KoPub바탕체", "Noto Serif KR"),
    ("함초롬바탕", "Noto Serif KR"),
    ("HCR Batang", "Noto Serif KR"),
    // Hanyang (HY) - myeongjo / kai
    ("HY견명조", "Noto Serif KR"),
    ("HYMyeongJo", "Noto Serif KR"),
    ("HY신명조", "Noto Serif KR"),
    ("HY궁서", "Noto Serif KR"),
    ("HYGungSo-Bold", "Noto Serif KR"),
    // ============================================================
    // Simplified Chinese - sans-serif (heiti / 黑体) → Noto Sans SC
    // ============================================================
    // Microsoft
    ("Microsoft YaHei", "Noto Sans SC"),
    ("Microsoft YaHei UI", "Noto Sans SC"),
    ("微软雅黑", "Noto Sans SC"),
    ("SimHei", "Noto Sans SC"),
    ("黑体", "Noto Sans SC"),
    ("DengXian", "Noto Sans SC"),
    ("DengXian Light", "Noto Sans SC"),
    ("等线", "Noto Sans SC"),
    // Apple / macOS
    ("PingFang SC", "Noto Sans SC"),
    ("苹方-简", "Noto Sans SC"),
    ("Heiti SC", "Noto Sans SC"),
    ("Heiti SC Light", "Noto Sans SC"),
    ("Heiti SC Medium", "Noto Sans SC"),
    ("STHeiti", "Noto Sans SC"),
    ("STHeiti Light", "Noto Sans SC"),
    ("华文黑体", "Noto Sans SC"),
    ("STXihei", "Noto Sans SC"),
    ("华文细黑", "Noto Sans SC"),
    // Founder (Fangzheng)
    ("FZHei-B01", "Noto Sans SC"),
    ("FZLanTingHei-S-DB", "Noto Sans SC"),
    ("方正黑体", "Noto Sans SC"),
    ("方正兰亭黑", "Noto Sans SC"),
    // Adobe Source Han / community
    ("Source Han Sans SC", "Noto Sans SC"),
    ("Source Han Sans CN", "Noto Sans SC"),
    ("Source Han Sans Simplified Chinese", "Noto Sans SC"),
    ("思源黑体", "Noto Sans SC"),
    ("思源黑体 CN", "Noto Sans SC"),
    // ============================================================
    // Simplified Chinese - serif (Song / Kai) → Noto Serif SC
    // ============================================================
    // Microsoft
    ("SimSun", "Noto Serif SC"),
    ("宋体", "Noto Serif SC"),
    ("NSimSun", "Noto Serif SC"),
    ("新宋体", "Noto Serif SC"),
    ("FangSong", "Noto Serif SC"),
    ("仿宋", "Noto Serif SC"),
    ("STFangsong", "Noto Serif SC"),
    ("华文仿宋", "Noto Serif SC"),
    ("KaiTi", "Noto Serif SC"),
    ("楷体", "Noto Serif SC"),
    ("STKaiti", "Noto Serif SC"),
    ("华文楷体", "Noto Serif SC"),
    // Apple / macOS
    ("Songti SC", "Noto Serif SC"),
    ("宋体-简", "Noto Serif SC"),
    ("STSong", "Noto Serif SC"),
    ("华文宋体", "Noto Serif SC"),
    // Founder
    ("FZShuSong-Z01", "Noto Serif SC"),
    ("方正书宋", "Noto Serif SC"),
    // Adobe Source Han / community
    ("Source Han Serif SC", "Noto Serif SC"),
    ("Source Han Serif CN", "Noto Serif SC"),
    ("Source Han Serif Simplified Chinese", "Noto Serif SC"),
    ("思源宋体", "Noto Serif SC"),
    ("思源宋体 CN", "Noto Serif SC"),
    // ============================================================
    // Traditional Chinese - sans-serif → Noto Sans TC
    // ============================================================
    // Microsoft
    ("Microsoft JhengHei", "Noto Sans TC"),
    ("Microsoft JhengHei UI", "Noto Sans TC"),
    ("微軟正黑體", "Noto Sans TC"),
    // Apple / macOS
    ("PingFang TC", "Noto Sans TC"),
    ("PingFang HK", "Noto Sans TC"),
    ("苹方-繁", "Noto Sans TC"),
    ("蘋方-繁", "Noto Sans TC"),
    ("Heiti TC", "Noto Sans TC"),
    ("Heiti TC Light", "Noto Sans TC"),
    ("Heiti TC Medium", "Noto Sans TC"),
    // Adobe Source Han / community
    ("Source Han Sans TC", "Noto Sans TC"),
    ("Source Han Sans TW", "Noto Sans TC"),
    ("Source Han Sans HK", "Noto Sans TC"),
    ("Source Han Sans Traditional Chinese", "Noto Sans TC"),
    ("思源黑體", "Noto Sans TC"),
    ("思源黑體 TC", "Noto Sans TC"),
    // ============================================================
    // Traditional Chinese - serif (Ming / Kai) → Noto Serif TC
    // ============================================================
    // Microsoft
    ("PMingLiU", "Noto Serif TC"),
    ("新細明體", "Noto Serif TC"),
    ("MingLiU", "Noto Serif TC"),
    ("細明體", "Noto Serif TC"),
    ("MingLiU_HKSCS", "Noto Serif TC"),
    ("PMingLiU-ExtB", "Noto Serif TC"),
    ("MingLiU-ExtB", "Noto Serif TC"),
    ("DFKai-SB", "Noto Serif TC"),
    ("標楷體", "Noto Serif TC"),
    // Apple / macOS
    ("Songti TC", "Noto Serif TC"),
    ("宋體-繁", "Noto Serif TC"),
    ("LiSong Pro", "Noto Serif TC"),
    ("儷宋 Pro", "Noto Serif TC"),
    ("BiauKai", "Noto Serif TC"),
    ("標楷體-繁", "Noto Serif TC"),
    // Adobe Source Han / community
    ("Source Han Serif TC", "Noto Serif TC"),
    ("Source Han Serif TW", "Noto Serif TC"),
    ("Source Han Serif HK", "Noto Serif TC"),
    ("Source Han Serif Traditional Chinese", "Noto Serif TC"),
    ("思源宋體", "Noto Serif TC"),
    ("思源宋體 TC", "Noto Serif TC"),
    // ============================================================
    // Pan-CJK alias normalization. PowerPoint emits the CJK names
    // when a theme references the pan-CJK Adobe / Google file; we
    // load the language-standalone files, so collapse the alias.
    // HK collapses to TC (Noto has no separate HK file).
    // ============================================================
    ("Noto Sans CJK JP", "Noto Sans JP"),
    ("Noto Serif CJK JP", "Noto Serif JP"),
    ("Noto Sans CJK KR", "Noto Sans KR"),
    ("Noto Serif CJK KR", "Noto Serif KR"),
    ("Noto Sans CJK SC", "Noto Sans SC"),
    ("Noto Serif CJK SC", "Noto Serif SC"),
    ("Noto Sans CJK TC", "Noto Sans TC"),
    ("Noto Serif CJK TC", "Noto Serif TC"),
    ("Noto Sans CJK HK", "Noto Sans TC"),
    ("Noto Serif CJK HK", "Noto Serif TC"),
];

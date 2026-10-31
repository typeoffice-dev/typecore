# Schemas

The schemas and definition files the coverage table, the schema instance round trip and the
geometry code read. Every file is a byte-exact copy of a published archive, verified by the SHA-256
below, except the descriptions under `ms-pptx/`, written by hand from a published document;
`.gitattributes` keeps their line endings and byte order marks.

## `ecma-376/`: ECMA-376 XSDs

| Archive | URL | Downloaded | SHA-256 |
| --- | --- | --- | --- |
| ECMA-376 Part 4, 5th edition (December 2016) | <https://ecma-international.org/wp-content/uploads/ECMA-376-4_5th_edition_december_2016.zip> | 2026-09-18 | `bd25da1109f73762356596918bf5ff8b74a1331642dba5f1c1d1dfc6bed34ecd` |
| ECMA-376 Part 2, 5th edition (December 2021) | <https://ecma-international.org/wp-content/uploads/ECMA-376-2_5th_edition_december_2021.zip> | 2026-09-18 | `1d489dc491168ea1f9e9a59063acc8dd5f02b4ad1d21aa7ec19ba9a58d020c70` |
| ECMA-376 Part 3, 5th edition (December 2015) | <https://ecma-international.org/wp-content/uploads/ECMA-376-3_5th_edition_december_2015.zip> | 2026-09-18 | `42294159fbbbe9393ccadac95b859d7729cc68d908898bcbe31034dda059daa8` |

A `.pptx` written by PowerPoint follows the transitional schemas, taken from Part 4's
`OfficeOpenXML-XMLSchema-Transitional.zip` and Part 2's `OpenPackagingConventions-XMLSchema.zip`.

| File | Namespace | SHA-256 |
| --- | --- | --- |
| `pml.xsd` | `http://schemas.openxmlformats.org/presentationml/2006/main` | `39c6396b7b1f096885c3ceba5dab30e3ee14291c45a1d6fa6038ec4db69d88d0` |
| `dml-main.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/main` | `6978ba7e889070b0c3cb5b546b23e5a6c3516134afc53b87a21f482ca33f3858` |
| `dml-chart.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/chart` | `4de4390a26e7e44e682ed98b39872cce2620f807f5b0de421567a43f74526388` |
| `dml-chartDrawing.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/chartDrawing` | `3fd0586f2637b98bb9886f0e0b67d89e1cc987c2d158cc7deb5f5b9890ced412` |
| `dml-diagram.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/diagram` | `809f77f658f71e10f5cfbf99e25c895a23a4e62c81210b59a2fe8c7fb24849d2` |
| `dml-lockedCanvas.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas` | `5cb76dabd8b97d1e9308a1700b90c20139be4d50792d21a7f09789f5cccd6026` |
| `dml-picture.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/picture` | `5d389d42befbebd91945d620242347caecd3367f9a3a7cf8d97949507ae1f53c` |
| `shared-commonSimpleTypes.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes` | `48675c4f82f6b097434d4b7e313635b790257cca58fa90dd0e8f19c9affa18ed` |
| `shared-relationshipReference.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/relationships` | `12264f3c03d738311cd9237d212f1c07479e70f0cbe1ae725d29b36539aef637` |
| `shared-math.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/math` | `132e44dc10f2959e3f585584e5d82e7b2e329691e3010646e497710bd9774152` |
| `shared-documentPropertiesExtended.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/extended-properties` | `bc92e36ccd233722d4c5869bec71ddc7b12e2df56059942cce5a39065cc9c368` |
| `shared-documentPropertiesCustom.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/custom-properties` | `9c085407751b9061c1f996f6c39ce58451be22a8d334f09175f0e89e42736285` |
| `shared-documentPropertiesVariantTypes.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes` | `7b5b7413e2c895b1e148e82e292a117d53c7ec65b0696c992edca57b61b4a74b` |
| `shared-bibliography.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/bibliography` | `0b364451dc36a48dd6dae0f3b6ada05fd9b71e5208211f8ee5537d7e51a587e2` |
| `shared-customXmlDataProperties.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/customXml` | `0ef4bb354ff44b923564c4ddbdda5987919d220225129ec94614a618ceafc281` |
| `shared-customXmlSchemaProperties.xsd` | `http://schemas.openxmlformats.org/schemaLibrary/2006/main` | `0d103b99a4a8652f8871552a69d42d2a3760ac6a5e3ef02d979c4273257ff6a4` |
| `shared-additionalCharacteristics.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/characteristics` | `3c6709101c6aaa82888df5d8795c33f9e857196790eb320d9194e64be2b6bdd8` |
| `opc-contentTypes.xsd` | `http://schemas.openxmlformats.org/package/2006/content-types` | `49ec1c03440a9b5590e69acdf92b200fe133697de0b05f43a129fb94d1885026` |
| `opc-relationships.xsd` | `http://schemas.openxmlformats.org/package/2006/relationships` | `607ffb6879cf5d5d765bfdfb2548f3f427ea964ddee6d08a15f0dc781749866d` |
| `mc.xsd` | `http://schemas.openxmlformats.org/markup-compatibility/2006` | `8adfe13647ff48d9536d89a6e24c1330a3cf269a18267163c05a2ad4a176bd65` |

`mc.xsd` is written from Part 3 clauses 7.2 to 7.7, which define the namespace in prose and
publish no schema file; it is the one file in the table above that is not a copy.

| File | Not a copy |
| --- | --- |
| `LICENSE.txt` | the notice on the origin and terms of the files in this directory |

WordprocessingML, SpreadsheetML, VML and Part 1's strict schemas are left out. `shared-math.xsd`
imports `wml.xsd` for the run properties of a math run inside a Word document; a tool reading these
schemas skips a reference into a namespace no loaded file declares.

## `ecma-376-strict/`: ECMA-376 Strict XSDs

| Archive | URL | Downloaded | SHA-256 |
| --- | --- | --- | --- |
| ECMA-376 Part 1, 5th edition (December 2016) | <https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip> | 2026-10-31 | `9d0bcad9cf06054785b03762fcfadbf6bab7e54a5f9d69434e34b7fd464d4129` |

The Strict conformance class's schemas, from Part 1's `OfficeOpenXML-XMLSchema-Strict.zip`
(SHA-256 `73fab4b04ddd93da020ed07583f755466dcaf69f115b2ff6649af7ae16a816f7`). `strict-percentages.py`
reads them beside the transitional ones to list the attributes a package written Strict states as
percentage strings (`crates/slideglance-pptx/src/strict_percentages.rs`).

| File | Namespace | SHA-256 |
| --- | --- | --- |
| `dml-chart.xsd` | `http://purl.oclc.org/ooxml/drawingml/chart` | `189b9631129a7d6c9f971b42b94c8942d260f11f81615f427db059bbf442cdc3` |
| `dml-chartDrawing.xsd` | `http://purl.oclc.org/ooxml/drawingml/chartDrawing` | `1943abd37970b25b355890f183c19a3b1a9b67a1420633030eb50ed5b278bec7` |
| `dml-diagram.xsd` | `http://purl.oclc.org/ooxml/drawingml/diagram` | `179cd2fa4b981e1e2faa9ce99bb18c5d4d896dc1edb144af50f5cc8c52eb8569` |
| `dml-lockedCanvas.xsd` | `http://purl.oclc.org/ooxml/drawingml/lockedCanvas` | `9c3038dd6ccc3472378be0e7c4e3e34013ee7a5619555e7463dd6d7e1d9bde1e` |
| `dml-main.xsd` | `http://purl.oclc.org/ooxml/drawingml/main` | `078871240cff323ddd22a395281421b737fa61508fd39ffaa2947ba2bc01175e` |
| `dml-picture.xsd` | `http://purl.oclc.org/ooxml/drawingml/picture` | `d36c91b21f80ec504cd05d40737e7e2104713d8ed7c6c8af51e5c6b778fd667c` |
| `pml.xsd` | `http://purl.oclc.org/ooxml/presentationml/main` | `63f991936d4b11ecdab09442043d2806f1b19383e6c49b13c64186bcf485fb0b` |
| `shared-commonSimpleTypes.xsd` | `http://purl.oclc.org/ooxml/officeDocument/sharedTypes` | `02df434395eb22d0e13aa2f6445b7f7fbecd3687c6dff238823bbdd3bd9cdf6a` |
| `shared-math.xsd` | `http://purl.oclc.org/ooxml/officeDocument/math` | `4c6e2aaed399993c80e67e848752dd9c0e177a8b671cf792f0c820496d037823` |
| `shared-relationshipReference.xsd` | `http://purl.oclc.org/ooxml/officeDocument/relationships` | `82409aacec09c8672eec2f8d7e44bec10c450649f31603659a8229b122a01163` |

## `ecma-376-geometries/`: preset geometry definitions

| Archive | URL | Downloaded | SHA-256 |
| --- | --- | --- | --- |
| ECMA-376 Part 1, 5th edition (December 2016) | <https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip> | 2026-10-14 | `9d0bcad9cf06054785b03762fcfadbf6bab7e54a5f9d69434e34b7fd464d4129` |
| `OfficeOpenXML-DrawingMLGeometries.zip` inside it | | | `a8517838a3a60492d267d1ff92e1ebd831adc04584de79a38a5532a68902abf6` |

| File | SHA-256 |
| --- | --- |
| `presetShapeDefinitions.xml` | `2f7c868d857c1e3c4b5a6068759fe0e07d77ad58377a6618d1b02ba3507b6939` |
| `presetTextWarpDefinitions.xml` | `89640bd4aeedfa2c578d1d1acc50d569865ebdef315fd4b468087c25e36acada` |

- The root element of `presetShapeDefinitions.xml` is spelled `presetShapeDefinitons`, as published.
- `presetShapeDefinitions.xml` defines `upDownArrow` twice, in two byte-identical entries, and
  `upArrow` not at all; the 1st edition's file (2006) has the same two entries. Every other
  `ST_ShapeType` token has exactly one definition.
- `ST_TextShapeType`'s `textNoShape` means no warp and has no definition; every other token has
  exactly one.

### Errata

`scripts/geometry-errata.xml` corrects `presetShapeDefinitions.xml` for `scripts/gen-geometry.py`,
which writes one table entry per name. It is not a published file; `presets.rs` records its
SHA-256 beside the source's.

- `<shape name="upArrow">` supplies `upArrow`: LibreOffice's definition, added to
  `oox/source/drawingml/customshapes/presetShapeDefinitions.xml` in LibreOffice core commit
  `14af57cc7a47195490815519b8a6b15c7e31bc75` (2013-08-15, fdo#56976) and carried by SlideGlance 1.
  Its path draws the vertices PowerPoint 16.113.4 for Mac draws, in PowerPoint's order
  (`testing/powerpoint-probes/up-arrow`); its text rectangle and connection sites are not measured.
- `<duplicate name="upDownArrow" resolution="identical">` keeps one of the two identical entries.

The generator refuses a name defined twice that no `<duplicate>` names, a `<duplicate>` whose
copies differ, and a `<shape>` for a name the published file defines.

## `open-xml-sdk/`: Microsoft extension namespaces

Microsoft publishes the XSDs of the PowerPoint and DrawingML extension namespaces only inside the
[MS-PPTX] and [MS-ODRAWXML] documents, not as files, so the Open XML SDK's JSON schema descriptions
under `data/schemas/` are used.

- Repository: <https://github.com/dotnet/Open-XML-SDK>
- Commit: `6fc8e1a90c0ed1a1eaeed42002e5bf946032d40e` (2026-03-13, "Schema update FY26 Q3 (#2018)")
- Downloaded: 2026-10-14 from `https://raw.githubusercontent.com/dotnet/Open-XML-SDK/<commit>/data/schemas/<file>`
- License: MIT, the repository's `LICENSE` at that commit, kept as `LICENSE.txt`.

`select_namespaces.py` is the selection rule and `selection.json` its output: every schema
description whose target namespace is PresentationML, DrawingML, a PowerPoint extension, a drawing
extension, ThemeML or Office Math, DrawingML for Word and Excel hosts left out. The model types are
generated from these descriptions, ECMA-376 namespaces included, because they also list where an
extension element may appear (`p14:vortex` among the children of `p:transition`); the XSDs in
`ecma-376/` stay the authority for the coverage table, so a description that departs from them
shows as an unbound row. A namespace with no schema
(`http://schemas.microsoft.com/office/mac/drawingml/2011/main`,
`http://schemas.microsoft.com/office/powerpoint/2015/10/main` and others) is not listed, and the
model keeps its content as opaque fragments. `namespaces.json` is the SDK's prefix table at the same
commit.

```bash
python3 select_namespaces.py <Open-XML-SDK data directory> > selection.json
```

| File | Prefix | Namespace | SHA-256 |
| --- | --- | --- | --- |
| `schemas_microsoft_com_office_drawing_2007_8_2_chart.json` | `c14` | `http://schemas.microsoft.com/office/drawing/2007/8/2/chart` | `a87f03fff8a2e9bcafb6b2d770b1b1d408ef597cbcc743d5d0077d770b56d79d` |
| `schemas_microsoft_com_office_drawing_2008_diagram.json` | `dsp` | `http://schemas.microsoft.com/office/drawing/2008/diagram` | `654979dbf3b39e9becf790f248a5e94ed17faebee9bc5eaa88c56b6a3fe0a181` |
| `schemas_microsoft_com_office_drawing_2010_chartDrawing.json` | `cdr14` | `http://schemas.microsoft.com/office/drawing/2010/chartDrawing` | `c8e17d0597d9f499a495fbdf0e9c087854ddfbd58b95ea1118f69877734ca223` |
| `schemas_microsoft_com_office_drawing_2010_compatibility.json` | `com14` | `http://schemas.microsoft.com/office/drawing/2010/compatibility` | `df4113bfb5ecfa17d9e92dec00008fcece290f1e93e627b53b2ac4f6c82b7c4d` |
| `schemas_microsoft_com_office_drawing_2010_diagram.json` | `dgm14` | `http://schemas.microsoft.com/office/drawing/2010/diagram` | `e4615901e46c5621ce309c6b3509ad59e2d65bcc7d59d036e1f5a197fc18150f` |
| `schemas_microsoft_com_office_drawing_2010_main.json` | `a14` | `http://schemas.microsoft.com/office/drawing/2010/main` | `bbbb587330d261e22db3b52e23f9ca5945f26274c1ef60286b087ef083e0922b` |
| `schemas_microsoft_com_office_drawing_2010_picture.json` | `pic14` | `http://schemas.microsoft.com/office/drawing/2010/picture` | `b5678ca6ffc7864369099096ef29a98e54714fef611d04a18c35f7a0554f567f` |
| `schemas_microsoft_com_office_drawing_2010_slicer.json` | `sle` | `http://schemas.microsoft.com/office/drawing/2010/slicer` | `39945ea6b76e18e471adecfb5e611693cc48764cb12821e5a91f2caa103e0a8f` |
| `schemas_microsoft_com_office_drawing_2012_chart.json` | `c15` | `http://schemas.microsoft.com/office/drawing/2012/chart` | `bc4d7331cc4f9c879489ba99359680614d272b5ed369e93ffc2cacdade45f0e5` |
| `schemas_microsoft_com_office_drawing_2012_chartStyle.json` | `cs` | `http://schemas.microsoft.com/office/drawing/2012/chartStyle` | `01c1c3f7e1cf03ba776bbdcf90b21713958eaeb1885fe377d95fbd2ec4cb1909` |
| `schemas_microsoft_com_office_drawing_2012_main.json` | `a15` | `http://schemas.microsoft.com/office/drawing/2012/main` | `62d8ca4b81a2b546372cc1df1aac8d6647872a2309341c472f62c2abb6b78ef5` |
| `schemas_microsoft_com_office_drawing_2012_timeslicer.json` | `tsle` | `http://schemas.microsoft.com/office/drawing/2012/timeslicer` | `9f0229bc2d558383fccdb3861cd551c21c2a82b1d3d6d8f1ad3d94204f61348b` |
| `schemas_microsoft_com_office_drawing_2013_main_command.json` | `oac` | `http://schemas.microsoft.com/office/drawing/2013/main/command` | `1550d92f8a18a6ad2b570b1e8d087b64ea380c9cccd971059c35852f3889ac70` |
| `schemas_microsoft_com_office_drawing_2014_chart.json` | `c16` | `http://schemas.microsoft.com/office/drawing/2014/chart` | `4ef679353604243f111f8b219efebadee3f0ec381576d906b452f619dcbbc054` |
| `schemas_microsoft_com_office_drawing_2014_chart_ac.json` | `c16ac` | `http://schemas.microsoft.com/office/drawing/2014/chart/ac` | `2c49d1583e325f02106ea8738444078b2f737813803fc9730e6a3ac9789c4996` |
| `schemas_microsoft_com_office_drawing_2014_chartex.json` | `cx` | `http://schemas.microsoft.com/office/drawing/2014/chartex` | `8a858dc4ef574ddae9438aa7cf3c1b1ef0c3e7210475951755d709ab4b2ee0f8` |
| `schemas_microsoft_com_office_drawing_2014_main.json` | `a16` | `http://schemas.microsoft.com/office/drawing/2014/main` | `0e6817250af1cc8fc848294e0697cf0d4b42b32afad186de035c7943d7419854` |
| `schemas_microsoft_com_office_drawing_2016_11_diagram.json` | `dgm1611` | `http://schemas.microsoft.com/office/drawing/2016/11/diagram` | `3a5c7ec64cad99eda8a738d1493afb07c1b78202207bcbd80fc796c02bda11f0` |
| `schemas_microsoft_com_office_drawing_2016_11_main.json` | `a1611` | `http://schemas.microsoft.com/office/drawing/2016/11/main` | `0eda50aa8a7edf001ebd584ceb72f9dfd1d553618f61c06e18b34f48188021d8` |
| `schemas_microsoft_com_office_drawing_2016_12_diagram.json` | `dgm1612` | `http://schemas.microsoft.com/office/drawing/2016/12/diagram` | `d8f06d22ef161d79e457593b010411df14c1da2d73b1dd15f3a2636a1c60c8a6` |
| `schemas_microsoft_com_office_drawing_2016_SVG_main.json` | `asvg` | `http://schemas.microsoft.com/office/drawing/2016/SVG/main` | `5c04ac7a4eee2bab828a73d9392108fa8ecd960c919cd0a5af6c2f7261e8708c` |
| `schemas_microsoft_com_office_drawing_2016_ink.json` | `aink` | `http://schemas.microsoft.com/office/drawing/2016/ink` | `d74615bcb11a4dc9a5a315abb87a9edcd5c91670a5bb39081610d3959dd33e00` |
| `schemas_microsoft_com_office_drawing_2017_03_chart.json` | `c16r3` | `http://schemas.microsoft.com/office/drawing/2017/03/chart` | `4a0e550873587c3e4aaa4710716633aad5042e16e83422c0df2c38475d609fdb` |
| `schemas_microsoft_com_office_drawing_2017_decorative.json` | `adec` | `http://schemas.microsoft.com/office/drawing/2017/decorative` | `d3a2bd422815aa2c2b9dfaa17e407bfe26cd3851e4fbfbe4505fd3338cb8108d` |
| `schemas_microsoft_com_office_drawing_2017_model3d.json` | `am3d` | `http://schemas.microsoft.com/office/drawing/2017/model3d` | `379f3f6991fa43cb841c0453c8341cb76317a39f9bdc821c5289a53b92e6a443` |
| `schemas_microsoft_com_office_drawing_2018_animation.json` | `aanim` | `http://schemas.microsoft.com/office/drawing/2018/animation` | `3e5fb82238a8b3434869f34e1132db342e484d1b8815da98fe4a83c3ead41665` |
| `schemas_microsoft_com_office_drawing_2018_animation_model3d.json` | `a3danim` | `http://schemas.microsoft.com/office/drawing/2018/animation/model3d` | `280b1213ffd14b11d2eafa565a9f013c4797929345b733ebb597fd2855c2142d` |
| `schemas_microsoft_com_office_drawing_2018_hyperlinkcolor.json` | `ahyp` | `http://schemas.microsoft.com/office/drawing/2018/hyperlinkcolor` | `d4385ad1be21551631eed6afca5749d86edb086bcb7526152d41f9048bfa484d` |
| `schemas_microsoft_com_office_drawing_2018_sketchyshapes.json` | `ask` | `http://schemas.microsoft.com/office/drawing/2018/sketchyshapes` | `ef5d5f127bc0539fc4ff0642c26df75a3c3e8b6ffc9999136c08cad674226209` |
| `schemas_microsoft_com_office_drawing_2020_classificationShape.json` | `aclsh` | `http://schemas.microsoft.com/office/drawing/2020/classificationShape` | `f4a69b11b5e697125e4f86c4e421ac850f0b41d0cd7cc16c255420459d79f03e` |
| `schemas_microsoft_com_office_drawing_2021_livefeed.json` | `alf` | `http://schemas.microsoft.com/office/drawing/2021/livefeed` | `114615c92e2c84901b7cba7f2e4af3e2aeb4b4cc447f15a3caf27bcfa84e4762` |
| `schemas_microsoft_com_office_drawing_2021_oembed.json` | `aoe` | `http://schemas.microsoft.com/office/drawing/2021/oembed` | `bc7ed659d9c478c787ff6b0cc7c5cba0afc526d4bc066ab08607d3697d151d3b` |
| `schemas_microsoft_com_office_drawing_2021_scriptlink.json` | `asl` | `http://schemas.microsoft.com/office/drawing/2021/scriptlink` | `5f5759961754a2b105f678833735c09fd67583945ffdb8c1d6fa900dca16968b` |
| `schemas_microsoft_com_office_drawing_2022_imageformula.json` | `aif` | `http://schemas.microsoft.com/office/drawing/2022/imageformula` | `ca0b8cfd923eed546ca61b5351adeaf1005db200c1a365e7313d2879a2d9b655` |
| `schemas_microsoft_com_office_powerpoint_2010_main.json` | `p14` | `http://schemas.microsoft.com/office/powerpoint/2010/main` | `d4d46ab1d4cfce8ba7dedef4dfcbabd20b137d876b83aeb13b406911dfe4df4c` |
| `schemas_microsoft_com_office_powerpoint_2012_main.json` | `p15` | `http://schemas.microsoft.com/office/powerpoint/2012/main` | `95bd6787306dcafe9ddfa9e5110953a1314aaf73fad3f1fd520ee2c818d6be3b` |
| `schemas_microsoft_com_office_powerpoint_2012_roamingSettings.json` | `pRoam` | `http://schemas.microsoft.com/office/powerpoint/2012/roamingSettings` | `a6b97f1ff0204bca8ba4287584309643fab862fc4fd98fa0369e78a49917b175` |
| `schemas_microsoft_com_office_powerpoint_2013_main_command.json` | `pc` | `http://schemas.microsoft.com/office/powerpoint/2013/main/command` | `e32c43433d1527ae172780e01016f0fb5ba70ec3011a396d66fce433d13d5228` |
| `schemas_microsoft_com_office_powerpoint_2015_main.json` | `p16` | `http://schemas.microsoft.com/office/powerpoint/2015/main` | `6cab0dd7e30116c89ab13d8b6c7efa2c8c326634ec0d63c5a2c9c448c1629ff5` |
| `schemas_microsoft_com_office_powerpoint_2017_10_main.json` | `p1710` | `http://schemas.microsoft.com/office/powerpoint/2017/10/main` | `b5029423db8bc7a1ff908725ec25efda18dd9329aa972b14e69e7d8b294cefdc` |
| `schemas_microsoft_com_office_powerpoint_2017_3_main.json` | `p173` | `http://schemas.microsoft.com/office/powerpoint/2017/3/main` | `64f47c47512886f98d49015c549d095d9e0afd1be85caadd719735d29becea6d` |
| `schemas_microsoft_com_office_powerpoint_2018_4_main.json` | `p184` | `http://schemas.microsoft.com/office/powerpoint/2018/4/main` | `872fe28920c3d42fe4eed574662f54fcf89c2e4e887c26046bea9944bbec48b5` |
| `schemas_microsoft_com_office_powerpoint_2018_8_main.json` | `p188` | `http://schemas.microsoft.com/office/powerpoint/2018/8/main` | `a8d47ac5d7e2824a16d239b70f9b1f8097167c5c41a5513181aaaba6b0ab993a` |
| `schemas_microsoft_com_office_powerpoint_2019_12_main.json` | `p1912` | `http://schemas.microsoft.com/office/powerpoint/2019/12/main` | `d9f2c344893bd9f2ed4469e550d152d2c2f0a41481e4dd23c9cb87f44e860035` |
| `schemas_microsoft_com_office_powerpoint_2019_9_main_command.json` | `pc2` | `http://schemas.microsoft.com/office/powerpoint/2019/9/main/command` | `de5b07c97758a9fee71b09dd4efb307ecf950535bf1fd7cbfd26a31c0199c373` |
| `schemas_microsoft_com_office_powerpoint_2020_02_main.json` | `p202` | `http://schemas.microsoft.com/office/powerpoint/2020/02/main` | `9489fb415b829c440d0a2d6b2353855d7fbfd00b952f9fc3a5e03464b5176f8d` |
| `schemas_microsoft_com_office_powerpoint_2021_06_main.json` | `p216` | `http://schemas.microsoft.com/office/powerpoint/2021/06/main` | `566bf04d6d32c55df340fa0aa9f79544071a3373dcd5e171cf8db4e3ab9a7301` |
| `schemas_microsoft_com_office_powerpoint_2022_03_main.json` | `p223` | `http://schemas.microsoft.com/office/powerpoint/2022/03/main` | `eea46411847290a52c8b91ea5ccd08577f76b73fe2918043254ad63834fd6ca4` |
| `schemas_microsoft_com_office_powerpoint_2022_08_main.json` | `p228` | `http://schemas.microsoft.com/office/powerpoint/2022/08/main` | `bfae05b48f1fe7f81ee581e069750ea7519dd79329906c5311154924744995fa` |
| `schemas_microsoft_com_office_powerpoint_2023_02_main.json` | `p232` | `http://schemas.microsoft.com/office/powerpoint/2023/02/main` | `f9e88ba05e92978f502a787af8ff40dfd1d8f3c58cb43f1e816772a8dd5a2179` |
| `schemas_microsoft_com_office_thememl_2012_main.json` | `thm15` | `http://schemas.microsoft.com/office/thememl/2012/main` | `9da118c3a4f2dc4b01ea3b9e4f0f01dc01c26bc21115ea68af92a7479e2af5b8` |
| `schemas_openxmlformats_org_drawingml_2006_chart.json` | `c` | `http://schemas.openxmlformats.org/drawingml/2006/chart` | `cc504f44275968b6c33386a2a21e34a112cac06865392f5a74483b2e80ed7c61` |
| `schemas_openxmlformats_org_drawingml_2006_chartDrawing.json` | `cdr` | `http://schemas.openxmlformats.org/drawingml/2006/chartDrawing` | `1edf4f5c5264788cacd0c9774620d360f5c223b8f82ea937736eebc361561a77` |
| `schemas_openxmlformats_org_drawingml_2006_compatibility.json` | `comp` | `http://schemas.openxmlformats.org/drawingml/2006/compatibility` | `02d84463c9d1d601a3b8dccc7b0e3f30c81c6cc8601b5da54a34bdc41022c41e` |
| `schemas_openxmlformats_org_drawingml_2006_diagram.json` | `dgm` | `http://schemas.openxmlformats.org/drawingml/2006/diagram` | `afd79f99aeb0b03f38d281911337f945455ecd6884ab96ec1ea81473be761548` |
| `schemas_openxmlformats_org_drawingml_2006_lockedCanvas.json` | `lc` | `http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas` | `abd87f49c264967ff20625d9873ac01024c55359443f8f5b278803a78c7f5d89` |
| `schemas_openxmlformats_org_drawingml_2006_main.json` | `a` | `http://schemas.openxmlformats.org/drawingml/2006/main` | `e760b534c96ee02745d2a8084f1be362826da4470a85d0b0102a67c3b1678ab7` |
| `schemas_openxmlformats_org_drawingml_2006_picture.json` | `pic` | `http://schemas.openxmlformats.org/drawingml/2006/picture` | `4a46ae4893068706255ac07e2f91b38804eced21e9485880096396c951de88ee` |
| `schemas_openxmlformats_org_officeDocument_2006_math.json` | `m` | `http://schemas.openxmlformats.org/officeDocument/2006/math` | `237395f1e5cee42e34ab12675251f5c01c212fe0dac5484aa36ffcbdfa58d892` |
| `schemas_openxmlformats_org_presentationml_2006_main.json` | `p` | `http://schemas.openxmlformats.org/presentationml/2006/main` | `b1fef2102bb6d422f39f102110dfec4b1980dd4dcf8c0eee40600130c8aaa2b8` |

| File | Upstream path | SHA-256 |
| --- | --- | --- |
| `LICENSE.txt` | `LICENSE` | `ed03ba352313a4ba7019d5bed4bd3218ac17f3e44442a3bb1aaff54dcca9a2bc` |
| `namespaces.json` | `data/namespaces.json` | `75fa0b8096f2f7702eb7b482c0885d1ab630aaad9907a2570625503febce5377` |

`parts/` holds the SDK's part descriptions (`data/parts/<file>` at the same commit), which name
each part's root element and where an extension element may be placed. Every file is a byte-exact
copy.

| File | SHA-256 |
| --- | --- |
| `parts/ChartColorStylePart.json` | `8cda9bfe405725e44d842c54573118668a477b8e184f7dffdd405cb4994d57ff` |
| `parts/ChartDrawingPart.json` | `2e3206819ebdf537ff3ce408787bd3f95b508f8d7c626d200efd47b03f3f64df` |
| `parts/ChartPart.json` | `f40dca18594ddd544c4ad0f6e4394ebb71f15743c97b2ad45e7c401035ee32a8` |
| `parts/ChartStylePart.json` | `d3e4463c46e4b260ba8eb76ab4b2a0683910702d47d890a4fbd4fdff58daba14` |
| `parts/CommentAuthorsPart.json` | `81f9e4a7e9c9f72598f8722f0078015e30ff6706e2b8a0c20e57404e29a6f36a` |
| `parts/ControlPropertiesPart.json` | `e7abcc752ade0100e76c3f1bca77e08f6606b49d8499e1d2427d4f9ef32d7240` |
| `parts/CoreFilePropertiesPart.json` | `c4a54496664a65f044a940deb24ad1fc4d61df1a838a0f564223fe2c18011974` |
| `parts/CustomFilePropertiesPart.json` | `48a49ecafd6018bb43195ccc21942b34f7b281aafb7959d9451bad534144cf06` |
| `parts/CustomPropertyPart.json` | `bd906101c348bb6c829719ec39ec4765d2b7d286abc6570786f4b59b0f2f080a` |
| `parts/CustomXmlPart.json` | `948d5dc671489df237536edfc2950952eb8deddc4a5c4b882192dd074173a542` |
| `parts/CustomXmlPropertiesPart.json` | `63beac676cbf653c289f95c5ab97e14d3705e87eeb4bba68cbfe24e3a4faf3f3` |
| `parts/DiagramColorsPart.json` | `1d4b253e577c216cd3e574fcd898c37f5523f2fda14b3cee75532f4bec549f98` |
| `parts/DiagramDataPart.json` | `43f6fc43a1d53974a178876001e98de216742a91735c5eaf2a3876ff9ff35ca9` |
| `parts/DiagramLayoutDefinitionPart.json` | `73341a38ade42dc2aa446be26ec0820a05bf7f209f81f8ec267abff9ad8543cc` |
| `parts/DiagramPersistLayoutPart.json` | `27a5930d565389c70cbdcff2491c70a1660640954f6a434d57b6b22764478055` |
| `parts/DiagramStylePart.json` | `c3b4c324fb62bdb9737c1aa07052bb7ca0700566dab22375955b039f5e08138e` |
| `parts/DigitalSignatureOriginPart.json` | `45bc02b9ee3c439f1dd5d41c99f6d3839a81bc9d80e58cf1b49f78aca991f18f` |
| `parts/DrawingsPart.json` | `cc0f3724bbb6c25d7fdd7a241843f5d708190cabc1ca6a9c16bd3adacdcce0d2` |
| `parts/EmbeddedControlPersistenceBinaryDataPart.json` | `13c744f81a95ee868c5a05b9b29c7e5c4e0341b342f86ce34906cef2dbf39b73` |
| `parts/EmbeddedControlPersistencePart.json` | `280bd38ee2ee2020377d045c57360184844474571c3cb48dca8f5887b0d7a2e8` |
| `parts/EmbeddedObjectPart.json` | `75181d4a615e6e6190975bb3c8c4de5462da2cae83563b9f420695f2c30c013d` |
| `parts/EmbeddedPackagePart.json` | `21c094afb4bd419e82ce893e62be2f4dae2e23d10e7297bf811b153fc6d123de` |
| `parts/ExtendedChartPart.json` | `b17a32b010255d107d4ba62d33ab86de62aa8eeb9cbbf6df6a4900ea6bc97007` |
| `parts/ExtendedFilePropertiesPart.json` | `1cc2153930ad466037860ab16a88b4d268bc3c991f2e4b0f1ae484618b4f24be` |
| `parts/FontPart.json` | `ef64ad904084e3c6d2cdae7473e79a734e386f294346357bc5b742d7018a0dbc` |
| `parts/HandoutMasterPart.json` | `7a781fd76e71a345114ea5ebe765c28722fa7d30aa5feea48bc2dc43a88e445d` |
| `parts/ImagePart.json` | `0b5735d390596625a7a31d95db432880bdb25e480e08735a1d992273f76034c8` |
| `parts/LabelInfoPart.json` | `b5fe4590c3cfe31200416b354e15bf6cc764e8ab5e8114c0cbe865fddb6251fd` |
| `parts/LegacyDiagramTextInfoPart.json` | `9de976ca9daf6361254245cf72f289dc16a5c85969715f02d638226ae422035b` |
| `parts/LegacyDiagramTextPart.json` | `d6b386c59c7a89c4855abe965a140273d4ede4c473abe2d9d82fae0248b54422` |
| `parts/Model3DReferenceRelationshipPart.json` | `06798408f83d610a64cb6ff36af4d688e47ec7718499bd7c4799188c6ac1e323` |
| `parts/NamedSheetViewsPart.json` | `509c333c95e5c604e4bd82e4e1168dc3aa03f0a7c249abaaafeb4e78470cb4c7` |
| `parts/NotesMasterPart.json` | `7dd75d7099fbe071217e0ae7cd4fd0da194f1493bb07b2e76b543dec1bef7120` |
| `parts/NotesSlidePart.json` | `abcd08fcc51414b2061813d9799e2ac5436a23fba0a1f215f2d27976c6a5676f` |
| `parts/PivotTableCacheDefinitionPart.json` | `f2bea73ead0350dc9c8e3f93daebee9aab454bff6921b4be9768837ee87c7ca9` |
| `parts/PivotTableCacheRecordsPart.json` | `24fede48071181604e7be17b74987bf6a6fc66e6555e9782e9e6909a77e394a2` |
| `parts/PivotTablePart.json` | `c8c8b8b3dac1ed71fa7da34c1273a86dda96eaaf13d55d7b39fd1ab5ccb150dc` |
| `parts/PowerPointAuthorsPart.json` | `1aa8a2d910751bebd269d010ad574944faa146e9e33c042ede5dd0c7c2d28b61` |
| `parts/PowerPointCommentPart.json` | `2256b7291317cd64ecdbf20256f82b0caef8ecbe97da879005ff34c253e30092` |
| `parts/PresentationDocument.json` | `113aeb0d25b4447d8563898a0ec080116e639ced93de4aeb8df1a675cca964b0` |
| `parts/PresentationPart.json` | `7c7a727ee58af99d286d2b84f00e9f095907a5d0b15cab2c01fd5c482f2befcd` |
| `parts/PresentationPropertiesPart.json` | `b4140d5e86b3214c722d7a9ae795660168ccd72c5d545e1b40ec4620e1366754` |
| `parts/QueryTablePart.json` | `94f75fc6cbc284e40acbdd9b397303390282ac84f65da5b38059f07114e9c1d8` |
| `parts/QuickAccessToolbarCustomizationsPart.json` | `85c2caa6ed4601b66d18a28cea370c84fea8dc02e55e5683b6ffe673843145a7` |
| `parts/RibbonAndBackstageCustomizationsPart.json` | `dd6a2d5f51266b1bd7dac681346e88985491634bf436688f0313dd89f2e302b0` |
| `parts/RibbonExtensibilityPart.json` | `61aea74f2f6cf1f448b8524a2b45f629b6203ea8e3d11ac084213b8b0a15002d` |
| `parts/SingleCellTablePart.json` | `37999506bc52bd10afc54980a648d07ed98c4ab463028c74a264b82bded3b5ce` |
| `parts/SlicersPart.json` | `d369f63b89fef21773852c53373e2fa7601637c8594d92adf8773b31e8172229` |
| `parts/SlideCommentsPart.json` | `7a9b76363ca92cfb124d0c996a6b8d78543827e154fc457b3bd0970946ed3327` |
| `parts/SlideLayoutPart.json` | `9ed94bad3a24086629da798eeeca88b00b6b30a4636b8fe8df9abf04d0a4be04` |
| `parts/SlideMasterPart.json` | `d0d214b9405cc2bf625bb04f93ee9f4f275fb45f109b9f93c7654837aad922e6` |
| `parts/SlidePart.json` | `a2d94efd4175783bb563a5834a86cadc5030c1dccd2e7abf252c79e75aeb777e` |
| `parts/SlideSyncDataPart.json` | `ae602a0ebd2f41391359bf6bdba3aacd5e308d573fa57c829737a42fe4614afd` |
| `parts/SpreadsheetPrinterSettingsPart.json` | `efdf4dd54b664433089e634310ebc79f80c6b83f490edb5db0e0b5ff8eebe52d` |
| `parts/TableDefinitionPart.json` | `07279384e1993fda703169705f430f7fb3d11ce88355ad3e393ec3b9dc2f0fa4` |
| `parts/TableStylesPart.json` | `22c03c85bcf7872a13a682dd58ec4ef947c1953431f28ec0253b7a441aa083e6` |
| `parts/ThemeOverridePart.json` | `ec5864fbd2051f6e56fb7ca16e9ae16b9ec10a3e547ebf1c7a867a468ab81d88` |
| `parts/ThemePart.json` | `90b37386e186f0ab2558cb3ab9a2e277515a273c808d2855a5ce4c38880b00f6` |
| `parts/ThumbnailPart.json` | `c7ff91f2ae886a711263d43633f3055fca22c3e51c6dd67326ccf42184b67c7d` |
| `parts/TimeLinePart.json` | `68bad9e0a4fc6a036384adb48be689a97d78f9af9b4f94ca4a0e229bb3b63fbd` |
| `parts/UserDefinedTagsPart.json` | `de6a87997a5ef9bccdac51c46524ba13de3af4bc59a2ba6304378199da12818f` |
| `parts/VbaDataPart.json` | `cbc3e074be2f2f6ffb4653f1777d1afd02b507e2690fe893560b4b9ba94bb251` |
| `parts/VbaProjectPart.json` | `aea917be33d8bc6c7a828079040ccebec3cb859ab1936043b595b09caf66286f` |
| `parts/ViewPropertiesPart.json` | `d41de585d0b076dd2edf0ac559b72e403cc00d427ee76830300446e478ff865b` |
| `parts/VmlDrawingPart.json` | `cba18dca18f9cb7646ecbc03edd8d9a49d5e1a6ed0d80ed8605fc680234b6dcb` |
| `parts/WebExTaskpanesPart.json` | `f77a05d28e7bfa079522a3c5c73709dccdefbd7403ee01c6ffd5e3f6a7237839` |
| `parts/WebExtensionPart.json` | `ee0d2e5e95691ef204ced3886d8e63de0c3204e16fbca689bf788fb529798401` |
| `parts/WorksheetCommentsPart.json` | `3d6a9826146f61470733127ada247336b03b9fcd6e3da532d5de010331bb14c6` |
| `parts/WorksheetPart.json` | `452147533f34b0580df3fa8dbbc14062a1d2901bb7c914bb68d59b25526e6d24` |
| `parts/WorksheetSortMapPart.json` | `fc130cae03a716f052d7735618aabcec87902ef154d1baadaef3fbbfd3e4a7a9` |
| `parts/WorksheetThreadedCommentsPart.json` | `bf519385b6d23eb8b28cd78f23c63a7fa7d6dd7f48bb7de09b8e36ad6e22588e` |
| `parts/XmlSignaturePart.json` | `ee0ae0ea09db0cdfae1bc11eef04ea2ff123c8dbdd548e7feec91b14689565f5` |

| File | Not a copy |
| --- | --- |
| `select_namespaces.py` | the selection rule |
| `selection.json` | the selection rule's output for the commit above |

## Verification

`verify.py` checks every file under the three directories above against the table that records it
and fails on a changed byte, a recorded file that is missing and a file no table records.
`rows.py` and `generate.py` run it on the directories they read and refuse to continue on a
mismatch. A table row with a `File` column and a `SHA-256` column records a copy or a file written
here; a `File` column and a `Not a copy` column lists a file that has no published original, so it
is listed without a hash.

```bash
python3 testing/schemas/verify.py
```

## `ms-pptx/`: what the SDK does not describe

The Open XML SDK publishes no description of some extension namespaces whose schema [MS-PPTX]
publishes, and places some elements it describes in none of the extensions [MS-PPTX] adds them
to. Each file here is one namespace, written by hand in the SDK's description form from the
[MS-PPTX] sections its `Source` field names, with the namespace's `Prefix` and `TargetNamespace`,
its `Types` where the SDK describes none, and a `Placements` list for each element [MS-PPTX] adds
to a type's content model. `tools/model-gen/gen.py` reads every file here with the SDK descriptions (its
`SUPPLEMENTS`), and `testing/coverage/rows.py` and `testing/schema-instances` read them through it;
`slideglance-ooxml`'s namespace table holds each file's prefix.

- Source: [MS-PPTX] PowerPoint (.pptx) Extensions to the Office Open XML File Format, revision 25.0
  (2024-08-20), <https://learn.microsoft.com/en-us/openspecs/office_standards/ms-pptx/>; the DOCX
  read was `[MS-PPTX]-240820.docx` (SHA-256 `7530fef0768c14bee58463c896718a90f020606a0677cab221a63080e93c8170`).

| File | Prefix | Namespace | [MS-PPTX] sections | SHA-256 |
| --- | --- | --- | --- | --- |
| `schemas_microsoft_com_office_powerpoint_2015_main.json` | `p16` | `http://schemas.microsoft.com/office/powerpoint/2015/main` | 2.2.17 (`designElem` in the `ext` of `p:nvPr`'s extension list), 2.5.1.1, 2.5.3.1, 5.6; placement only, the SDK describes the type | `32fb31a97c7843126f4184abbe711001f669e774e7ddb7e3a804c7b58ddd84e7` |
| `schemas_microsoft_com_office_powerpoint_2015_09_main.json` | `p159` | `http://schemas.microsoft.com/office/powerpoint/2015/09/main` | 2.2.1 (`morph` in the choice of `p:CT_SlideTransition`), 2.6.1.1, 2.6.3.1, 2.6.4.1, 5.4 | `af6c5ba014af6d5efc3a1ceab700f2a6c3c7967d357ea31c9df2dbebf77854d2` |

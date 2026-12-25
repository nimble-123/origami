# Changelog

## [0.9.1](https://github.com/nimble-123/origami/compare/v0.9.0...v0.9.1) (2026-12-25)


### Documentation

* describe the shared lexer from abap-syntax ([#285](https://github.com/nimble-123/origami/issues/285)) ([7cfca12](https://github.com/nimble-123/origami/commit/7cfca1201f695dab522e1ef5e916e6450d0300fd))

## [0.9.0](https://github.com/nimble-123/origami/compare/v0.8.2...v0.9.0) (2026-12-17)


### Features

* **abap:** ASSIGN itab[ … ] instead of READ TABLE … ASSIGNING (ABAP-FIX-045) ([#265](https://github.com/nimble-123/origami/issues/265)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))
* **abap:** style "cleaner" with ABAP Cleaner's line breaks ([#266](https://github.com/nimble-123/origami/issues/266)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))
* **cli:** fix presets (all, cleaner-default, -ID) and origami fix --list-rules ([#268](https://github.com/nimble-123/origami/issues/268)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))
* **cli:** layout_revision in --version --json, pinnable in origami.toml ([#269](https://github.com/nimble-123/origami/issues/269)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))


### Fixes

* **abap:** ABAP-FIX-039 leaves the German and French "Ressource" alone ([#273](https://github.com/nimble-123/origami/issues/273)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))


### Formatting output

* **abap:** FUNCTION with an interface laid out like a method signature (ABAP-FUNCTION-001) ([#271](https://github.com/nimble-123/origami/issues/271)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))
* **abap:** keep comment lines in front of the closing period where they are (ABAP-SPACE-001) ([#267](https://github.com/nimble-123/origami/issues/267)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))
* **abap:** PARAMETERS and SELECT-OPTIONS aligned like declarations, within the line width (ABAP-SELSCREEN-001) ([#272](https://github.com/nimble-123/origami/issues/272)) ([cb05992](https://github.com/nimble-123/origami/commit/cb059925fa275bd3e30ad59d0cb5f396392488ac))

## [0.8.2](https://github.com/nimble-123/origami/compare/v0.8.1...v0.8.2) (2026-12-16)


### Formatting output

* **abap:** recognize chains with pragmas, DML chains and DIV/MOD as names (ABAP-DECL-001) ([#264](https://github.com/nimble-123/origami/issues/264)) ([d62b98e](https://github.com/nimble-123/origami/commit/d62b98e5639046f643689d34d96bfb5faaa98d11))
* **abap:** recognize statements and 8.16 additions missing against the keyword docs (ABAP-CASE-001) ([#262](https://github.com/nimble-123/origami/issues/262)) ([321385f](https://github.com/nimble-123/origami/commit/321385faf60ecb4a79efb280ee534b739c3c78fc))

## [0.8.1](https://github.com/nimble-123/origami/compare/v0.8.0...v0.8.1) (2026-12-13)


### Fixes

* **abap:** a statement starting with * behind a moved period never lands in column 1 ([#255](https://github.com/nimble-123/origami/issues/255)) ([a3b42b2](https://github.com/nimble-123/origami/commit/a3b42b2b1d1031a31b55c3a51313c2435204f418))
* **core:** origami fix reaches its result in one run when a period or comma follows a comment ([#252](https://github.com/nimble-123/origami/issues/252)) ([ec46641](https://github.com/nimble-123/origami/commit/ec46641c02041eae11a3d47e880b7b51f3e689f3))

## [0.8.0](https://github.com/nimble-123/origami/compare/v0.7.0...v0.8.0) (2026-12-02)


### Features

* **core:** ABAP-FIX-018 and 019 (assert_true, assert_false, assert_subrc) ([#239](https://github.com/nimble-123/origami/issues/239)) ([70c0e49](https://github.com/nimble-123/origami/commit/70c0e49b630912af628e958bd6879ee4542ed6ac))
* **core:** ABAP-FIX-038 writes known CDS names in CamelCase ([#240](https://github.com/nimble-123/origami/issues/240)) ([4218f0b](https://github.com/nimble-123/origami/commit/4218f0b9f6a89c002e570e21de48e2f84830cf77))
* **core:** ABAP-FIX-039 corrects typos in comments ([#225](https://github.com/nimble-123/origami/issues/225)) ([ba558ad](https://github.com/nimble-123/origami/commit/ba558ad3141362d6962856eef903373ede3d6169))
* **core:** ABAP-FIX-040 to 042 on local declarations ([#228](https://github.com/nimble-123/origami/issues/228)) ([f55ae25](https://github.com/nimble-123/origami/commit/f55ae25171ff6c69697c367c57dd5af23926c85c))
* **core:** check and name tables for ABAP-FIX-038 (CamelCase names) ([#236](https://github.com/nimble-123/origami/issues/236)) ([c055f9b](https://github.com/nimble-123/origami/commit/c055f9be22311c3fcd120d1457c10d45d25afbb5))
* **core:** check for ABAP-FIX-039 (typos in comments) ([#220](https://github.com/nimble-123/origami/issues/220)) ([eb4d8a6](https://github.com/nimble-123/origami/commit/eb4d8a608d840e8711d405aed2b9411f08b70df8))
* **core:** checks for ABAP-FIX-018 and 019 (assert_true, assert_false, assert_subrc) ([#234](https://github.com/nimble-123/origami/issues/234)) ([e078526](https://github.com/nimble-123/origami/commit/e078526729dac21e035c3d8b0c40def37f40d85b))
* **core:** checks for ABAP-FIX-040 to 042 on local declarations (E5) ([#222](https://github.com/nimble-123/origami/issues/222)) ([2c17a15](https://github.com/nimble-123/origami/commit/2c17a15a96d34fcf8af97d750ee7f841df9b1e2d))
* **core:** checks for the warnings ABAP-FIX-043 and 044 ([#226](https://github.com/nimble-123/origami/issues/226)) ([f41006b](https://github.com/nimble-123/origami/commit/f41006b392400762fbf06fafa1830691b1d0809d))
* **core:** report warnings of fix rules that change nothing (W006, W007) ([#221](https://github.com/nimble-123/origami/issues/221)) ([863ee82](https://github.com/nimble-123/origami/commit/863ee824e3b32f7adf2fa4ef3351a4c712927733))
* **core:** warn about unused parameters and variables (ABAP-FIX-043, 044) ([#230](https://github.com/nimble-123/origami/issues/230)) ([077d1bd](https://github.com/nimble-123/origami/commit/077d1bd10b624a137f3e36d7004f5445808d5328))


### Fixes

* **core:** ABAP-FIX-022 leaves an empty statement whose period is glued to the next token ([#243](https://github.com/nimble-123/origami/issues/243)) ([3695d71](https://github.com/nimble-123/origami/commit/3695d71e479517813e069efda615c3fa9336326e))
* **core:** count offset and length access as a use of the variable ([#219](https://github.com/nimble-123/origami/issues/219)) ([9b39714](https://github.com/nimble-123/origami/commit/9b3971484b2446e7df85528a601c058dc47d7f68))
* **core:** make format idempotent for a comment line that fits only when moved left ([#229](https://github.com/nimble-123/origami/issues/229)) ([47e856f](https://github.com/nimble-123/origami/commit/47e856f57159db07466b7195fcb5f133bb3a0b37))

## [0.7.0](https://github.com/nimble-123/origami/compare/v0.6.0...v0.7.0) (2026-12-01)


### Features

* **cli:** let the GitHub Action run origami fix ([#208](https://github.com/nimble-123/origami/issues/208)) ([1fdd1e3](https://github.com/nimble-123/origami/commit/1fdd1e3acac0f05f1a598138b6f3b874a5ca3b06))
* **core:** let the playground run origami fix ([#210](https://github.com/nimble-123/origami/issues/210)) ([f34656f](https://github.com/nimble-123/origami/commit/f34656f1354abc948abc2a78002a13760eac44ff))
* **vscode:** preview and apply origami fix from the editor ([#206](https://github.com/nimble-123/origami/issues/206)) ([7b46017](https://github.com/nimble-123/origami/commit/7b4601738cec46541402f7d23a0bd82eb04044fe))


### Fixes

* **vscode:** format a document when origami.toml has a warning ([#207](https://github.com/nimble-123/origami/issues/207)) ([c5b499a](https://github.com/nimble-123/origami/commit/c5b499ac8d0ec423db5439f7fa9342f549b0aeea))

## [0.6.0](https://github.com/nimble-123/origami/compare/v0.5.0...v0.6.0) (2026-12-01)


### Features

* **abap:** add the rewrite rules ABAP-FIX-004, 005, 007, 008 and 009 ([#161](https://github.com/nimble-123/origami/issues/161)) ([f5e957c](https://github.com/nimble-123/origami/commit/f5e957ccd841143f802b6ebbc840c0b66bc313f9))
* **abap:** add the rewrite rules ABAP-FIX-006 and 010 to 015 ([#172](https://github.com/nimble-123/origami/issues/172)) ([188492b](https://github.com/nimble-123/origami/commit/188492b2881d5f9fabd7ed7c6e737dcc6114bd36))
* **abap:** add the rewrite rules ABAP-FIX-016, 017, 020 and 021 ([#176](https://github.com/nimble-123/origami/issues/176)) ([806223e](https://github.com/nimble-123/origami/commit/806223e772ac27142fcf76a0fe68570e8724f093))
* **abap:** add the rewrite rules ABAP-FIX-022 to 026 and unchain ABAP-FIX-004 and 005 ([#187](https://github.com/nimble-123/origami/issues/187)) ([682ba68](https://github.com/nimble-123/origami/commit/682ba685d6a531ba26fa907fadb9b6eda0f8c461))
* **abap:** add the rewrite rules ABAP-FIX-027 to 031 ([#190](https://github.com/nimble-123/origami/issues/190)) ([bf46444](https://github.com/nimble-123/origami/commit/bf4644410bc1b5a53166c89ed72b36c185d41166))
* **abap:** add the rewrite rules ABAP-FIX-032 to 034 ([#196](https://github.com/nimble-123/origami/issues/196)) ([da56173](https://github.com/nimble-123/origami/commit/da561737f8194f42991b6f30f440d0f948c8386c))
* **cds:** add the rewrite rule CDS-FIX-001 ([#201](https://github.com/nimble-123/origami/issues/201)) ([c1f16cb](https://github.com/nimble-123/origami/commit/c1f16cb943e70fceef7c5dd8352804dc3848c3d2))
* **cli:** add origami fix, an opt-in command that rewrites code with verified rules (experimental) ([#150](https://github.com/nimble-123/origami/issues/150)) ([70ca397](https://github.com/nimble-123/origami/commit/70ca397f926546484886e64db15d7778f75d5cff))
* **core:** let origami fix rewrite CDS sources ([#192](https://github.com/nimble-123/origami/issues/192)) ([027ec85](https://github.com/nimble-123/origami/commit/027ec85e59453bbfad249f06f4c1d626aed234a7))
* **core:** let rewrite edits add statements and re-close a block ([#183](https://github.com/nimble-123/origami/issues/183)) ([b34ef62](https://github.com/nimble-123/origami/commit/b34ef6237facebbcf2eaf687543fad6cc6f4d8c4))
* **core:** let rewrite edits change and remove comments and create a pragma ([#189](https://github.com/nimble-123/origami/issues/189)) ([8ff848b](https://github.com/nimble-123/origami/commit/8ff848b37b5786580385a0d56d4e3cf2a5223db4))
* **core:** let rewrite edits remove and split statements ([#178](https://github.com/nimble-123/origami/issues/178)) ([78cbc42](https://github.com/nimble-123/origami/commit/78cbc4229609278dc9eac391a641e30d18f4095b))
* **core:** let rewrite rules replace token sequences, and add the abap_release setting ([#159](https://github.com/nimble-123/origami/issues/159)) ([8d04294](https://github.com/nimble-123/origami/commit/8d04294c9fa5532937e08d4ba02245747bbe34be))


### Fixes

* **abap:** leave chains of one in multi-statement structures as ABAP Cleaner does (ABAP-FIX-003) ([#156](https://github.com/nimble-123/origami/issues/156)) ([9fb1667](https://github.com/nimble-123/origami/commit/9fb1667ec095740b3c28dd7f3869eaa54d6df153))
* **abap:** make origami fix idempotent on the cases stress seed 575 found ([#200](https://github.com/nimble-123/origami/issues/200)) ([ccf2f8e](https://github.com/nimble-123/origami/commit/ccf2f8e7aca114e2c81ff790003e270161e0617b))
* **core:** check the structure level in the ABAP-FIX-003 check ([#155](https://github.com/nimble-123/origami/issues/155)) ([0b6fcad](https://github.com/nimble-123/origami/commit/0b6fcadcb1d94d07d333cf0eed3657f27a6bee4f))
* **core:** keep blank lines in front of comments when a rewrite starts at their token ([#164](https://github.com/nimble-123/origami/issues/164)) ([782c8d2](https://github.com/nimble-123/origami/commit/782c8d2f26f6a87c50e0634fdf2cb4c4d3cba005))
* **core:** leave elements with STRUCTURE to ABAP-FIX-015 and settle the open readings ([#171](https://github.com/nimble-123/origami/issues/171)) ([bf41e3b](https://github.com/nimble-123/origami/commit/bf41e3b1c511ce56856b661be13ada79d405fcca))
* **core:** let the ABAP-FIX-020 check enforce two settled readings ([#177](https://github.com/nimble-123/origami/issues/177)) ([181ce64](https://github.com/nimble-123/origami/commit/181ce6440782317239a420b21e8ec756a1b7a366))
* **core:** make format and fix idempotent on the cases a sweep of stress seeds found ([#204](https://github.com/nimble-123/origami/issues/204)) ([d303e72](https://github.com/nimble-123/origami/commit/d303e72b1ec3be5eeb9bcbabd52b1c73d622593b))
* **core:** read CDS annotations strictly and let two runs meet at a comment ([#197](https://github.com/nimble-123/origami/issues/197)) ([c8f0c0c](https://github.com/nimble-123/origami/commit/c8f0c0c3de6ce43abe5486ba0be7b6936a327aab))


### Formatting output

* **abap:** keep keywords in upper case in MODIFY ENTITIES OPERATIONS and MODIFY AUGMENTING ENTITIES (ABAP-CASE-001) ([#169](https://github.com/nimble-123/origami/issues/169)) ([5b354b7](https://github.com/nimble-123/origami/commit/5b354b7f2183f099aed2445068567a8fa6b5cfb5))
* **abap:** keep keywords in upper case that a statement's grammar did not know (ABAP-CASE-001) ([#168](https://github.com/nimble-123/origami/issues/168)) ([04262ee](https://github.com/nimble-123/origami/commit/04262ee55d982fd1f46e647b64af84586a847a0c))

## [0.5.0](https://github.com/nimble-123/origami/compare/v0.4.4...v0.5.0) (2026-11-26)


### Features

* **site:** rebuild the website as a dark product page with live editor and terminal windows ([#121](https://github.com/nimble-123/origami/issues/121)) ([f43357e](https://github.com/nimble-123/origami/commit/f43357e9ba08028db8b6fe347d9264e4185d20c6))

## [0.4.4](https://github.com/nimble-123/origami/compare/v0.4.3...v0.4.4) (2026-11-26)


### Fixes

* **cds:** keep a one-line block comment in front of a token in a unit left as written ([#123](https://github.com/nimble-123/origami/issues/123)) ([a9e36a0](https://github.com/nimble-123/origami/commit/a9e36a0f4d404c997e9cbdf7cfd8754289a3d2f5))


### Formatting output

* **abap:** align method signatures, COND and logical expressions with ABAP Cleaner (ABAP-METHODS-001, ABAP-COND-001, ABAP-COND-002) ([#122](https://github.com/nimble-123/origami/issues/122)) ([e5dbfdf](https://github.com/nimble-123/origami/commit/e5dbfdf9962014f98375fd54e9de75aeda94d026))

## [0.4.3](https://github.com/nimble-123/origami/compare/v0.4.2...v0.4.3) (2026-11-26)


### Fixes

* **abap:** accept macros with templates, more SQL aggregates and pragma-led declarations ([#106](https://github.com/nimble-123/origami/issues/106)) ([9fb2983](https://github.com/nimble-123/origami/commit/9fb2983efe1cb8c1bb9224bc5e74f4f329b1598d))
* **cds:** bound case nesting and keep comment lines before a closing bracket indented (CDS-BLOCK-001, CDS-KEY-001) ([#113](https://github.com/nimble-123/origami/issues/113)) ([f12da00](https://github.com/nimble-123/origami/commit/f12da006b3a027a8b71c80d65a4054e51c0e2513))
* **cli:** close the option injection in --changed and validate MCP tool arguments ([#109](https://github.com/nimble-123/origami/issues/109)) ([20773db](https://github.com/nimble-123/origami/commit/20773db0cf75f3951ad5eb15e0cabe137b4009c5))
* **cli:** find origami.toml from subdirectories, keep symlinks, survive a closed stdout ([#108](https://github.com/nimble-123/origami/issues/108)) ([3971310](https://github.com/nimble-123/origami/commit/39713101acfc974a3aa8ca486cfb0824e52a85b0))
* **core:** enforce the 255-character limit for comment lines and close two gaps in the self-check ([#112](https://github.com/nimble-123/origami/issues/112)) ([f275ed4](https://github.com/nimble-123/origami/commit/f275ed42ced8e4403593b629177d256430485c10))
* **site:** playground timeout loop, keyboard access, self-hosted fonts and a CSP ([#105](https://github.com/nimble-123/origami/issues/105)) ([dfca0c7](https://github.com/nimble-123/origami/commit/dfca0c74416d9ee7313c6b2887093893e0a80b79))
* **vscode:** log errors always, survive early binary exits, find the binary reliably ([#104](https://github.com/nimble-123/origami/issues/104)) ([a4c29de](https://github.com/nimble-123/origami/commit/a4c29de66f0beb6fcb8ccc0f467c3266e7d92c5f))


### Formatting output

* **abap:** keep an overlong comment line as written instead of the whole file (ABAP-COMMENT-003) ([#117](https://github.com/nimble-123/origami/issues/117)) ([fee245d](https://github.com/nimble-123/origami/commit/fee245d793671a55b0c4d3a691488f68336fb975))
* **abap:** keep names spelled like constructor keywords in operand positions (ABAP-CASE-001) ([#120](https://github.com/nimble-123/origami/issues/120)) ([32d71dc](https://github.com/nimble-123/origami/commit/32d71dc14b12491c1015064dc233d7e88ec3d93e))
* **abap:** keep parameter tables aligned across comment lines (ABAP-CALL-003, ABAP-ALIGN-001) ([#118](https://github.com/nimble-123/origami/issues/118)) ([3b05469](https://github.com/nimble-123/origami/commit/3b05469876bee4685d18d013ee75415fdcf5ef90))
* **abap:** treat GET node as an event block (ABAP-EVENT-001) ([#107](https://github.com/nimble-123/origami/issues/107)) ([f2f5dad](https://github.com/nimble-123/origami/commit/f2f5dadbff5f470f43da33f6f75214fbc658613c))
* **abap:** upper-case the newer SQL aggregate functions, keep the operand of BASE as written (ABAP-CASE-001) ([#119](https://github.com/nimble-123/origami/issues/119)) ([13ba036](https://github.com/nimble-123/origami/commit/13ba0360c97f83b1f21428dd6840f1e94d665fcc))

## [0.4.2](https://github.com/nimble-123/origami/compare/v0.4.1...v0.4.2) (2026-11-26)


### Fixes

* **abap:** recognize CATCH SYSTEM-EXCEPTIONS and ENDCATCH ([#97](https://github.com/nimble-123/origami/issues/97)) ([3cb63d4](https://github.com/nimble-123/origami/commit/3cb63d4d5b8bcd77417d8c396c3a71ee8b4e7fb9))
* **abap:** upper-case RAP handler parameter keywords in aligned signatures ([#87](https://github.com/nimble-123/origami/issues/87)) ([9a5493e](https://github.com/nimble-123/origami/commit/9a5493e4efd59aab9c359d96f2a13110bd85057a))


### Formatting output

* **abap:** calls and constructor expressions with two or more parameters always break (ABAP-CALL-001, ABAP-VALUE-001) ([#93](https://github.com/nimble-123/origami/issues/93)) ([e100557](https://github.com/nimble-123/origami/commit/e1005570d4dd5fc7521a34c37d0d85fe76e732d3))
* **abap:** EML clauses on their own lines (ABAP-EML-001) ([#95](https://github.com/nimble-123/origami/issues/95)) ([6b65cfd](https://github.com/nimble-123/origami/commit/6b65cfd1dae9f934f10465baa724db28a34efa63))
* **abap:** iterations in constructor expressions (ABAP-VALUE-002) ([#94](https://github.com/nimble-123/origami/issues/94)) ([3912b04](https://github.com/nimble-123/origami/commit/3912b0496624fb15d679c5f12be16902682520a8))
* **abap:** key components after WITH KEY one per line (ABAP-ALIGN-010) ([#99](https://github.com/nimble-123/origami/issues/99)) ([6e2b5f3](https://github.com/nimble-123/origami/commit/6e2b5f31f850f1df79d635c341964501c8d09765))
* **abap:** method signature tables below the method name (ABAP-METHODS-001) ([#91](https://github.com/nimble-123/origami/issues/91)) ([ba318cf](https://github.com/nimble-123/origami/commit/ba318cfb983e7d145919bdcf238a5370783f9674))
* **abap:** one item per line in CLEAR:, FREE:, SORT and CATCH (ABAP-ALIGN-009) ([#90](https://github.com/nimble-123/origami/issues/90)) ([33c3156](https://github.com/nimble-123/origami/commit/33c3156f241739641f4fe87c0039a3e50ac7d07a))
* **abap:** structures align as ABAP Cleaner (ABAP-ALIGN-003, ABAP-DECL-002) ([#92](https://github.com/nimble-123/origami/issues/92)) ([7a52274](https://github.com/nimble-123/origami/commit/7a5227431ce143477f30198d04f97ac3f1c9af66))

## [0.4.1](https://github.com/nimble-123/origami/compare/v0.4.0...v0.4.1) (2026-11-25)


### Fixes

* **cds:** leave lists with braces as written ([#85](https://github.com/nimble-123/origami/issues/85)) ([136855f](https://github.com/nimble-123/origami/commit/136855f8678a62e1cbdd50962c0f6e9604c7af8e))
* **cds:** no blank lines around an element laid out as a header ([#74](https://github.com/nimble-123/origami/issues/74)) ([681460a](https://github.com/nimble-123/origami/commit/681460a3fbc3b52f668bdabe6b98cba459f742d4))
* **cds:** split a one-line block after a case in its unit ([#82](https://github.com/nimble-123/origami/issues/82)) ([2c3705a](https://github.com/nimble-123/origami/commit/2c3705a82d534de88adf1d88661eda0b8f900aa7))
* **cds:** split a one-line block after an end-of-line comment in its unit ([#77](https://github.com/nimble-123/origami/issues/77)) ([9ef845c](https://github.com/nimble-123/origami/commit/9ef845ca7a1eeca870c1150be115cbffa17721b1))


### Formatting output

* **cds:** function parameters after =&gt; one per line (CDS-ALIGN-003) ([#83](https://github.com/nimble-123/origami/issues/83)) ([9302be8](https://github.com/nimble-123/origami/commit/9302be8bd129446ab77067d9607352733d3455f9))
* **cds:** one field per line in group by and define view name lists (CDS-ALIGN-004) ([#80](https://github.com/nimble-123/origami/issues/80)) ([dfa256a](https://github.com/nimble-123/origami/commit/dfa256a8c1468cafb0e3d7d0c087d3121a1a4bf1))
* **cds:** parameters of a data source one per line (CDS-ALIGN-002) ([#81](https://github.com/nimble-123/origami/issues/81)) ([ff4cc2d](https://github.com/nimble-123/origami/commit/ff4cc2d379b829149c32d6a70f044caf4bf92ab4))

## [0.4.0](https://github.com/nimble-123/origami/compare/v0.3.1...v0.4.0) (2026-11-25)


### Features

* add the style option (aligned, compact) ([#60](https://github.com/nimble-123/origami/issues/60)) ([f96a7ea](https://github.com/nimble-123/origami/commit/f96a7ea764d204836d4a835c4f454989928f6b1d))


### Fixes

* **cds:** no alias padding for elements laid out as a header ([#71](https://github.com/nimble-123/origami/issues/71)) ([56aaf72](https://github.com/nimble-123/origami/commit/56aaf729ce8f8064fc471d39fa59bb323e5759f2))


### Formatting output

* **abap:** add blank lines between sections, groups and classes (ABAP-BLANK-002) ([#68](https://github.com/nimble-123/origami/issues/68)) ([6b891a0](https://github.com/nimble-123/origami/commit/6b891a020df813c07351c923ea32f1da3e769399))
* **abap:** align declarations in columns (ABAP-ALIGN-008, ABAP-DECL-001) ([#66](https://github.com/nimble-123/origami/issues/66)) ([f914f5f](https://github.com/nimble-123/origami/commit/f914f5f2858e8f03a7ae2dac711b13e5857c5fdf))
* **abap:** align parameter keywords and = across groups (ABAP-CALL-002) ([#63](https://github.com/nimble-123/origami/issues/63)) ([bf6f1e5](https://github.com/nimble-123/origami/commit/bf6f1e54d7730567b048cd0c3ce6af17f9818d37))
* **abap:** blank line after the declarations at the start of a file (ABAP-BLANK-002) ([#70](https://github.com/nimble-123/origami/issues/70)) ([5043104](https://github.com/nimble-123/origami/commit/504310440dfcece76600e2812bb21ac085b6f8a8))
* **abap:** CALL FUNCTION groups as one aligned table (ABAP-CALL-003) ([#64](https://github.com/nimble-123/origami/issues/64)) ([47d3f1c](https://github.com/nimble-123/origami/commit/47d3f1c8b87019c0e8a30b536c1a0f2354009c4b))
* **abap:** comment spacing and blank lines after comments (ABAP-COMMENT-003) ([#67](https://github.com/nimble-123/origami/issues/67)) ([5be0770](https://github.com/nimble-123/origami/commit/5be0770f64abb6e4f2af44024745f06c6dd3a9a6))
* **abap:** indent continuation lines by one level (ABAP-INDENT-001) ([#62](https://github.com/nimble-123/origami/issues/62)) ([cd21c27](https://github.com/nimble-123/origami/commit/cd21c279a4eeb1eb8e374838651d7a7687468832))
* **abap:** method signatures as tables behind the name (ABAP-METHODS-001) ([#65](https://github.com/nimble-123/origami/issues/65)) ([d3f2258](https://github.com/nimble-123/origami/commit/d3f22588ebd19df01f78443f5879bc7e98ebfd32))
* **cds:** aligned aliases and blank lines between view sections (CDS-ALIGN-001, CDS-BLANK-002) ([#69](https://github.com/nimble-123/origami/issues/69)) ([8f42d5e](https://github.com/nimble-123/origami/commit/8f42d5e517e5fb81d125183ed649f76c5c2c11df))

## [0.3.1](https://github.com/nimble-123/origami/compare/v0.3.0...v0.3.1) (2026-11-24)


### Fixes

* **cds:** keep line breaks of glued units inside a block ([#55](https://github.com/nimble-123/origami/issues/55)) ([b66f86a](https://github.com/nimble-123/origami/commit/b66f86a9f2a4a30ebdae814c6f7c82cbc482d904))
* **cds:** split a one-line block that holds a comment ([#57](https://github.com/nimble-123/origami/issues/57)) ([b2d09e6](https://github.com/nimble-123/origami/commit/b2d09e6665c8e6f12f1eed7f3b12ccd0fe029e05))
* two nightly fuzz findings (glued period after a comment, where inside braces) ([#52](https://github.com/nimble-123/origami/issues/52)) ([2131d11](https://github.com/nimble-123/origami/commit/2131d11457904d80f5a610f840b98b53b616685f))

## [0.3.0](https://github.com/nimble-123/origami/compare/v0.2.3...v0.3.0) (2026-11-24)


### Features

* replace the logo with a polygon crane ([#47](https://github.com/nimble-123/origami/issues/47)) ([362a5d7](https://github.com/nimble-123/origami/commit/362a5d715adc5b8feb329c4fcd19030d4eab481c))
* **site:** add the crane photos, a larger app icon and the README lockup ([#49](https://github.com/nimble-123/origami/issues/49)) ([fa6c0c8](https://github.com/nimble-123/origami/commit/fa6c0c843986df08692692890bb9265f3ccab4e0))

## [0.2.3](https://github.com/nimble-123/origami/compare/v0.2.2...v0.2.3) (2026-11-23)


### Fixes

* **release:** expect no blank before the period in the smoke fixture ([#45](https://github.com/nimble-123/origami/issues/45)) ([81bb609](https://github.com/nimble-123/origami/commit/81bb6093d141e35a7f55a53fd96014715ffa6787))

## [0.2.2](https://github.com/nimble-123/origami/compare/v0.2.1...v0.2.2) (2026-11-23)


### Fixes

* **abap:** upper-case NULLS FIRST and NULLS LAST in ORDER BY ([#40](https://github.com/nimble-123/origami/issues/40)) ([65651bc](https://github.com/nimble-123/origami/commit/65651bc6887a25f45131fdad68a679f0c7da16d4))


### Formatting output

* **abap:** align COND/SWITCH expressions and SELECT field lists (ABAP-COND-002, ABAP-SQL-003) ([#37](https://github.com/nimble-123/origami/issues/37)) ([84f0095](https://github.com/nimble-123/origami/commit/84f0095307a5768d78ca3631cb00e11392b41bb9))
* **abap:** align consecutive assignments, test methods, redefinitions and aliases (ABAP-ALIGN-004..007) ([#38](https://github.com/nimble-123/origami/issues/38)) ([7d27bfd](https://github.com/nimble-123/origami/commit/7d27bfdadb047c7ca3d87f79d29b14f419262473))
* **abap:** no space before a period or comma, and aligned ABAP Doc parameters (ABAP-SPACE-001, ABAP-DOC-001) ([#36](https://github.com/nimble-123/origami/issues/36)) ([8ef522f](https://github.com/nimble-123/origami/commit/8ef522f7f736c51373c7f68f0b47a9e4142a18ea))
* **cds:** break before WHERE, GROUP BY, HAVING and UNION in queries (CDS-CLAUSE-001) ([#34](https://github.com/nimble-123/origami/issues/34)) ([8e046ac](https://github.com/nimble-123/origami/commit/8e046ac21ca6aad969baa8f9bad3a285859cf3cf))

## [0.2.1](https://github.com/nimble-123/origami/compare/v0.2.0...v0.2.1) (2026-11-23)


### Fixes

* publish a release whose test-corpus output did not change ([#31](https://github.com/nimble-123/origami/issues/31)) ([98e4b4f](https://github.com/nimble-123/origami/commit/98e4b4f903512cf511a751c1674f6ee648d58e9b))

## [0.2.0](https://github.com/nimble-123/origami/compare/v0.1.1...v0.2.0) (2026-11-23)


### Features

* **site:** run the playground in a Web Worker; test wasm and the extension in CI ([#17](https://github.com/nimble-123/origami/issues/17)) ([9cda61c](https://github.com/nimble-123/origami/commit/9cda61c435c56f6a678cae2008ff87f755c2cdda))


### Fixes

* bound memory and time on deeply nested and huge input (W004) ([#27](https://github.com/nimble-123/origami/issues/27)) ([92086f8](https://github.com/nimble-123/origami/commit/92086f895ab12daed138d4b1222eaa7043449002))
* **cli:** harden the CLI and the MCP server ([#21](https://github.com/nimble-123/origami/issues/21)) ([cbe2106](https://github.com/nimble-123/origami/commit/cbe21063c5cbd6e627f210781a22edf5a703d447))
* idempotency at every setting, and a working nightly fuzz build ([#14](https://github.com/nimble-123/origami/issues/14)) ([7aad17a](https://github.com/nimble-123/origami/commit/7aad17a965b54171005d99c20ba50a043cc18bc4))
* settle units left as written, and keep a mid-file U+FEFF off the first byte ([#22](https://github.com/nimble-123/origami/issues/22)) ([c6fee44](https://github.com/nimble-123/origami/commit/c6fee4449c7653b60d047153e372a9760a1dbde1))

## [0.1.1](https://github.com/nimble-123/origami/compare/v0.1.0...v0.1.1) (2026-11-23)


### Fixes

* **abap:** keep the rest of a VALUE row after a parameter keyword ([#4](https://github.com/nimble-123/origami/issues/4)) ([05fc99d](https://github.com/nimble-123/origami/commit/05fc99d5b14032c8682faf19d7b72ae4361c2f18))


### Formatting output

* **abap:** upper-case keywords wherever they stand (ABAP-CASE-001) ([#9](https://github.com/nimble-123/origami/issues/9)) ([0074466](https://github.com/nimble-123/origami/commit/0074466ff9958ceadd729000aee3852e3f081eee))
* **abap:** write identifiers without lower-case letters in lower case (ABAP-CASE-002) ([#10](https://github.com/nimble-123/origami/issues/10)) ([b7850e5](https://github.com/nimble-123/origami/commit/b7850e51fe380ca16c0f19673a6d5d92b180af01))

## 0.1.0 (2026-11-22)


### Features

* **abap:** CALL FUNCTION and CALL METHOD groups, chains, pragmas, more statements ([ff5e470](https://github.com/nimble-123/origami/commit/ff5e470d40a79da4e17ec80206aea59d54ff7bb2))
* **abap:** chains of keyword statements and more statements ([dd7a841](https://github.com/nimble-123/origami/commit/dd7a841cb9b624f17299bec97fc8e70f2d4e70ed))
* **abap:** classic ABAP grammar for reports, events, FORM routines and function modules ([27d20bb](https://github.com/nimble-123/origami/commit/27d20bbd984407732ebb2eedf486b363168ae292))
* **abap:** EML layout (ABAP-EML-001) ([5677791](https://github.com/nimble-123/origami/commit/567779142da76cc8de91845eafd33170b316bea2))
* **abap:** grammar up to SAP_BASIS 8.16, checked against the abaplint catalog ([9584a1c](https://github.com/nimble-123/origami/commit/9584a1ce7376ac3420310da0eaa39692fca7dafa))
* **abap:** printer, statement-level layout and ABAP style batch 1 ([e7b8c06](https://github.com/nimble-123/origami/commit/e7b8c067663661d0599809a88d7c23797eefbf19))
* **cds:** case elements, DCL grants, CLI benchmark and release workflow ([a32d2a1](https://github.com/nimble-123/origami/commit/a32d2a16e08d1822c56660d2e368a45e83280d12))
* **cds:** grammar-based annotations and definition headers ([87f9170](https://github.com/nimble-123/origami/commit/87f91707410ba53955b7db761a8a46955684c65e))
* **cli:** origami --review with notes on introduced line breaks ([d53303b](https://github.com/nimble-123/origami/commit/d53303b741488dd1460b47d315a2ac7f5073a2f4))
* complete ABAP layout (M1) and structural layout for the CDS family ([af228d3](https://github.com/nimble-123/origami/commit/af228d3433195368918e3186a12a30b956eb3e7f))
* **core:** explain infrastructure for introduced line breaks ([66817f0](https://github.com/nimble-123/origami/commit/66817f0c07ffd080a4dbcbba8cdd9558f4ad1cdc))
* **core:** rule spans and note sentences for line breaks ([7fe2e50](https://github.com/nimble-123/origami/commit/7fe2e5043eb9def8a912585de4cea820a9b9187a))
* partial formatting, MCP server, dynpro flow logic, CI action and new output formats ([bb11104](https://github.com/nimble-123/origami/commit/bb1110489bb5da52eef6514d3700f3b9c786ad44))
* **vscode:** Preview Changes and Apply Preview ([5ef69fc](https://github.com/nimble-123/origami/commit/5ef69fc7e5c04a6e92a63b738f4271854655841c))
* **vscode:** VS Code extension for files and ADT documents ([3a57fdf](https://github.com/nimble-123/origami/commit/3a57fdfe07e42612128c6a9da0403027ec3d9c37))
* walking skeleton for the origami ABAP and CDS formatter (M0) ([061a364](https://github.com/nimble-123/origami/commit/061a36448aa8cf670c49e7d4fc89fa825d3037bf))
* website, playground, brand, Homebrew and release automation ([d3791a7](https://github.com/nimble-123/origami/commit/d3791a7342417085241cdc7501bef6fc4691aa01))


### Fixes

* **abap:** database DML breaks before every clause (ABAP-SQL-001) ([ecfe2b1](https://github.com/nimble-123/origami/commit/ecfe2b11606414db0359ed6fd74b9062e1dc187c))
* **abap:** fuzzing fixes, ASSIGN keyword case, ABAP Cleaner output comparison ([5e399ab](https://github.com/nimble-123/origami/commit/5e399aba7bc877f630e66ceca3a2b22878587721))
* **abap:** upper-case SINGLE and DISTINCT in SELECT ... FROM ... FIELDS (ABAP-SQL-001) ([156b4a7](https://github.com/nimble-123/origami/commit/156b4a7855ade75a6f464d9e91b517e28cc3504b))
* **layout:** comment after the period and fill width (ABAP-COMMENT-002, ABAP-WIDTH-001) ([574fd3b](https://github.com/nimble-123/origami/commit/574fd3b10e030811d048b537fcbca59861c83255))
* **mcp:** format_files stays below the working directory ([49b213a](https://github.com/nimble-123/origami/commit/49b213a88f6acc2a48193dc0e7e1804d875bcd2c))
* robustness fixes from longer fuzzing runs ([22c8ac2](https://github.com/nimble-123/origami/commit/22c8ac2399ff2f26e936b14351bd8d5aa94317ae))
* six layout fixes found by a mutation stress test ([537fbe5](https://github.com/nimble-123/origami/commit/537fbe536ebcd216dac0a3fb54317ed98cc47c6b))


### Performance

* benchmark matrix with per-file percentiles, cold and warm starts, agents and threads ([cdaeea7](https://github.com/nimble-123/origami/commit/cdaeea7e664859b43c6a5708ca3407e12845f5c6))
* faster formatting, printer tests and an adoption guide ([17ec570](https://github.com/nimble-123/origami/commit/17ec5706ba6f6ac0161450453bec9704f2440677))


### Formatting output

* **abap:** keep SELECT FROM dbtab on the first line in the strict syntax (ABAP-SQL-001) ([9f90de7](https://github.com/nimble-123/origami/commit/9f90de796fd037aa72bb367837f7e88b8c6bd401))

## Changelog

All notable changes to origami are documented here. From 0.1.0 on,
[release-please](https://github.com/googleapis/release-please) writes this file
from [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)
(see [CONTRIBUTING.md](CONTRIBUTING.md)). Within a style edition, every output
change names its STYLE rule ID in the commit message. Detailed notes on the
work before 0.1.0: [docs/development-history.md](docs/development-history.md).

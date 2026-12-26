# Third-Party Audio Assets Provenance

Tonus bundles compact, commercially safe **CC0 1.0 Universal** real acoustic guitar sample banks
packed into `.tnbank` (`TNBANK01`) mono Ogg Vorbis containers by `scripts/pack_guitar_banks.py`.

## Upstream Source

- **Repository:** `https://github.com/facebookincubator/Meta-open-sound`
- **Commit SHA:** `a35af6ccc89efbb119778d41d12db03ecafb3889`
- **License:** **CC0 1.0 Universal (Public Domain Dedication)** — compatible with Tonus's `MIT OR Apache-2.0` license with no attribution obligation required (recorded here for full supply-chain provenance).
- **Collections Used:**
  - `systems/instruments/meta-steel-guitar` (18 zones × 2 layers: `Vel01`, `Vel03`, 48 kHz mono)
  - `systems/instruments/meta-nylon-guitar` (18 zones × 2 layers: `Vel01Finger`, `Vel03Pick`, 48 kHz mono)
- **Packing Spec:** 18 sparse zones covering all 6 standard open strings natively + every chromatic note E2–E5 (`MIDI 40–76`) within `±1` semitone, `2.5 s` max sustain (`100 ms` cosine fade-out), `2 ms` attack pre-roll, mono Ogg Vorbis `48 kbps`, offline `tonus-dsp` NSDF pitch tagging (`120–600 ms` steady tail).

## Generated Banks

| File | Zones | Size (Bytes) | Size (KiB) | CRC-32 | SHA-256 | Source `SHA256SUMS` Verified |
|---|---:|---:|---:|---|---|---:|
| `assets/audio/steel_guitar.tnbank` | 36 | 567,710 | 554.4 | `0x4ed25714` | `6f79049d78c792a1a4781dd5ffcd2f7324847994ab88c4b6c049e9d5509adff4` | 379 / 379 OK |
| `assets/audio/nylon_guitar.tnbank` | 36 | 570,139 | 556.8 | `0x4684ebd1` | `832e2e475291a567b9e50f72fd471ed9623b484a0d425b7fa89406ede7ff2ce0` | 352 / 352 OK |

**Combined Bank Footprint:** `1,137,849` bytes (`1.09 MiB`).

## Source Files — `meta-steel-guitar` → `steel_guitar.tnbank`

| MIDI | Note | Layer | Source File | Source SHA-256 | Detected Hz | Offset (¢) | Clarity | Packed OGG Bytes |
|---:|---|---|---|---|---:|---:|---:|---:|
| 40 | E2 | `Vel01` | `INSGuitarSteel_StringLowE_Vel01_E2_01.ogg` | `a5c46bf56925d738523458065a4d35e5d20f196143faed5123c8634361501009` | 82.444 | +0.78 | 0.991 | 15,811 |
| 40 | E2 | `Vel03` | `INSGuitarSteel_StringLowE_Vel03_E2_01.ogg` | `96fde5b81e2d8e2d4bb69f509ba7f19d6b46f59de351552c21ea49a0c9711962` | 83.064 | +13.75 | 0.980 | 14,454 |
| 42 | Fs2 | `Vel01` | `INSGuitarSteel_StringLowE_Vel01_Fs2_01.ogg` | `c6838fb963de916421b2d86009210764f43877f9ea87ed45a620ffc066276313` | 92.496 | -0.04 | 0.990 | 16,175 |
| 42 | Fs2 | `Vel03` | `INSGuitarSteel_StringLowE_Vel03_Fs2_01.ogg` | `8a87e88d1e456d6eb305ac5cb90127204532dfb14a9bb2da5248ac9b8836b2fc` | 93.411 | +16.99 | 0.986 | 15,322 |
| 44 | Gs2 | `Vel01` | `INSGuitarSteel_StringLowE_Vel01_Gs2_01.ogg` | `6c4f906a9df1d02e63e09bf919fc4e9e76f5c810f62cab6e8e62e114119631ef` | 104.468 | +10.67 | 0.989 | 17,063 |
| 44 | Gs2 | `Vel03` | `INSGuitarSteel_StringLowE_Vel03_Gs2_01.ogg` | `f0bb7afc8aeaae446fe9697ef2cd2d068dd71be05f5901d07c8d3bb70b4bce1e` | 104.430 | +10.03 | 0.992 | 16,502 |
| 45 | A2 | `Vel01` | `INSGuitarSteel_StringA_Vel01_A2_01.ogg` | `5110a8218ac6723c2cc37dd6b792f365ed76148f623d10edddfa23019eb2f885` | 110.167 | +2.63 | 0.995 | 13,918 |
| 45 | A2 | `Vel03` | `INSGuitarSteel_StringA_Vel03_A2_01.ogg` | `6aa682d42a29953c16b04e0abc55286346fda6426dca59ce442ec9b1c0dc1bd2` | 110.236 | +3.71 | 0.989 | 14,588 |
| 47 | B2 | `Vel01` | `INSGuitarSteel_StringA_Vel01_B2_01.ogg` | `75f33a110301f3be37013a08b3711765f76b2f99e4c48d45e43b61674ecff2a8` | 123.634 | +2.29 | 0.994 | 14,817 |
| 47 | B2 | `Vel03` | `INSGuitarSteel_StringA_Vel03_B2_01.ogg` | `a97289b4f3a260e1582b31bd7d3236871469d28f8ce08979dcaa97e53b09ed72` | 123.980 | +7.13 | 0.992 | 14,768 |
| 49 | Cs3 | `Vel01` | `INSGuitarSteel_StringA_Vel01_Cs3_01.ogg` | `6cb97a06cd92b37f5a5ad93c4bb1b1ee30f69670fe530f45a1122c9f06fb2f55` | 138.549 | -0.53 | 0.997 | 14,205 |
| 49 | Cs3 | `Vel03` | `INSGuitarSteel_StringA_Vel03_Cs3_01.ogg` | `66ec9ef26eaa3bab02ca38ebdcf616d6676a4ff3bb004a5652cb62e136516528` | 138.962 | +4.62 | 0.995 | 15,468 |
| 50 | D3 | `Vel01` | `INSGuitarSteel_StringD_Vel01_D3_01.ogg` | `22f3862521158efbed7954a219a6baf8d9d66b88714ff30216cc2fc43748600c` | 146.882 | +0.58 | 0.997 | 13,229 |
| 50 | D3 | `Vel03` | `INSGuitarSteel_StringD_Vel03_D3_01.ogg` | `1bd9fd5dd3f4b5dafa62be47e7104b17c5291e66e455543024777ebdcbf90420` | 147.300 | +5.50 | 0.989 | 14,549 |
| 52 | E3 | `Vel01` | `INSGuitarSteel_StringD_Vel01_E3_01.ogg` | `ac5628457797a4d030f753835068317dd0abc3ef7f83c2589659ce7d28c1a62e` | 164.611 | -2.13 | 0.998 | 16,161 |
| 52 | E3 | `Vel03` | `INSGuitarSteel_StringD_Vel03_E3_01.ogg` | `e25637f0bc8445818c2826719446ace99db749526977744cb29731cddd2a8b53` | 164.946 | +1.38 | 0.994 | 14,729 |
| 54 | Fs3 | `Vel01` | `INSGuitarSteel_StringD_Vel01_Fs3_01.ogg` | `c8919874d5468efa2ef001a0b15e1a09e2f4c5c28f9f8115d33acae21c776627` | 184.593 | -3.79 | 0.994 | 16,644 |
| 54 | Fs3 | `Vel03` | `INSGuitarSteel_StringD_Vel03_Fs3_01.ogg` | `91f0378487e46b7b799b8a6e0926a445d7a6f574f7af551b63b206516ea7273b` | 185.326 | +3.07 | 0.994 | 14,830 |
| 55 | G3 | `Vel01` | `INSGuitarSteel_StringG_Vel01_G3_01.ogg` | `ac241e6442693e437242cb6d20aa97fe3cff298938e76fc55e7b56cec627937e` | 197.303 | +11.49 | 0.994 | 15,850 |
| 55 | G3 | `Vel03` | `INSGuitarSteel_StringG_Vel03_G3_01.ogg` | `de3de7b7e87c07b47f23ce92162aca96c239f5ea8e01fbff2c236a21ab611893` | 196.847 | +7.48 | 0.987 | 15,444 |
| 57 | A3 | `Vel01` | `INSGuitarSteel_StringG_Vel01_A3_01.ogg` | `802e68243a831d86c404ec558e2c1d806f7b9c92d4dd8bb2584dd7f73dbb9982` | 220.962 | +7.55 | 1.000 | 16,610 |
| 57 | A3 | `Vel03` | `INSGuitarSteel_StringG_Vel03_A3_01.ogg` | `a51a57f4f476eea480ab3a31579b159af80a5298082a9ec3622e54f9c5c1ba1d` | 221.456 | +11.42 | 0.997 | 15,862 |
| 59 | B3 | `Vel01` | `INSGuitarSteel_StringB_Vel01_B3_01.ogg` | `6fbe92f8276fd3df8d7d1a9ac9dcf49dc6148376db818f35458ea7c0607a2acb` | 247.722 | +5.46 | 0.997 | 16,903 |
| 59 | B3 | `Vel03` | `INSGuitarSteel_StringB_Vel03_B3_01.ogg` | `9263de3b0b4c95009b82c897fae6cf0099b35dfb81d1c9f430bf1c2621ae704e` | 248.811 | +13.05 | 0.982 | 15,044 |
| 61 | Cs4 | `Vel01` | `INSGuitarSteel_StringB_Vel01_Cs4_01.ogg` | `f860f9da92a4188d3726407ed6445d40e3bf465ae8c2083e9eed2cde8ea42d06` | 277.860 | +4.23 | 0.998 | 15,978 |
| 61 | Cs4 | `Vel03` | `INSGuitarSteel_StringB_Vel03_Cs4_01.ogg` | `48774d4cc315f75de1be946bfb728337e0151cfed2512294b4a7ebd576a39151` | 279.188 | +12.48 | 0.992 | 17,390 |
| 64 | E4 | `Vel01` | `INSGuitarSteel_StringHighE_Vel01_E4_01.ogg` | `b2f6a24537c70f22e529b1dba1f41ed1d4a26612a735992bf5b5bbdb304eefed` | 329.977 | +1.83 | 0.999 | 16,770 |
| 64 | E4 | `Vel03` | `INSGuitarSteel_StringHighE_Vel03_E4_01.ogg` | `e78e82ac2b97a6cffeadcffaf0978de9f40754e760e5560952ca1a43645f0d2d` | 330.762 | +5.95 | 0.988 | 13,998 |
| 67 | G4 | `Vel01` | `INSGuitarSteel_StringHighE_Vel01_G4_01.ogg` | `652dba0895f5022435163003f6e17963f4e97b323c8c0df087c4f90bf15c850d` | 393.061 | +4.70 | 0.999 | 16,549 |
| 67 | G4 | `Vel03` | `INSGuitarSteel_StringHighE_Vel03_G4_01.ogg` | `10cc7ce31aa61137f53afd3387c41b263b2472a3a711ae52cea95e50ab796b63` | 394.317 | +10.22 | 0.996 | 15,344 |
| 70 | As4 | `Vel01` | `INSGuitarSteel_StringHighE_Vel01_As4_01.ogg` | `05b7abbf0b97d9e88bc77b002e5561117564537e7e0db335335420dc449eb424` | 465.831 | -1.24 | 1.000 | 16,604 |
| 70 | As4 | `Vel03` | `INSGuitarSteel_StringHighE_Vel03_As4_01.ogg` | `2496f3e024e93e8868a63421e87c9b6be15cb587b60478618b4d27e6ae9566bf` | 466.296 | +0.49 | 0.999 | 15,390 |
| 73 | Cs5 | `Vel01` | `INSGuitarSteel_StringHighE_Vel01_Cs5_01.ogg` | `ff7fec17c412910a7bf395d5a1fb96e04d9b0da9251a061a70a3fdb680b5767f` | 554.172 | -0.60 | 0.998 | 17,719 |
| 73 | Cs5 | `Vel03` | `INSGuitarSteel_StringHighE_Vel03_Cs5_01.ogg` | `17d682912a3b4e055fdb5403b107773e13fd0d27c4052a111f53c66497daa414` | 556.303 | +6.04 | 0.998 | 17,176 |
| 76 | E5 | `Vel01` | `INSGuitarSteel_StringHighE_Vel01_E5_01.ogg` | `ca5263762b926c44726d11e33da38549cd68c1870b3109930abab3cdc568ab6d` | 660.563 | +3.43 | 0.979 | 17,499 |
| 76 | E5 | `Vel03` | `INSGuitarSteel_StringHighE_Vel03_E5_01.ogg` | `06ca40adbbc0353dcd98330dde1b71387197fb502a94d314b29f25a50131fb69` | 661.668 | +6.33 | 0.998 | 17,451 |

## Source Files — `meta-nylon-guitar` → `nylon_guitar.tnbank`

| MIDI | Note | Layer | Source File | Source SHA-256 | Detected Hz | Offset (¢) | Clarity | Packed OGG Bytes |
|---:|---|---|---|---|---:|---:|---:|---:|
| 40 | E2 | `Vel01Finger` | `INSGuitarNylon_StringLowE_Vel01Finger_E2_01.ogg` | `145ce2503392ccf2d042e3f4cdbcebeec8acf45178850eae8ab1988e6fafb623` | 82.145 | -5.50 | 0.990 | 15,375 |
| 40 | E2 | `Vel03Pick` | `INSGuitarNylon_StringLowE_Vel03Pick_E2_01.ogg` | `38e9e6d8b1a1700c6aefb11610d83319b009fcb1fb2168cebb5a157de4ab7619` | 82.522 | +2.41 | 0.977 | 16,011 |
| 42 | Fs2 | `Vel01Finger` | `INSGuitarNylon_StringLowE_Vel01Finger_Fs2_01.ogg` | `136b7f80f042e2dadabce120839a6c0db35fadb9aecae5fecbb05d82c92b8a7c` | 91.746 | -14.15 | 0.992 | 13,391 |
| 42 | Fs2 | `Vel03Pick` | `INSGuitarNylon_StringLowE_Vel03Pick_Fs2_01.ogg` | `6151ea488bb45cdc7e396b337071110c4c8e8861cac318a63beca06aae6ac566` | 92.653 | +2.88 | 0.984 | 16,741 |
| 44 | Gs2 | `Vel01Finger` | `INSGuitarNylon_StringLowE_Vel01Finger_Gs2_01.ogg` | `06737bc5a2613b343b14418d2454a56615b9d5b06e2538fdafa8c858efee29d5` | 104.053 | +3.77 | 0.994 | 12,727 |
| 44 | Gs2 | `Vel03Pick` | `INSGuitarNylon_StringLowE_Vel03Pick_Gs2_01.ogg` | `c0332e28e92ad839aacc4e212227f9ecd6b1cff877b1d92a7dfe7de1abb38d57` | 104.122 | +4.93 | 0.990 | 15,021 |
| 45 | A2 | `Vel01Finger` | `INSGuitarNylon_StringA_Vel01Finger_A2_01.ogg` | `bdccb28f3c24422351d9f8aece2c53efbb8b8ef69df571457aadc6612a882d9d` | 110.119 | +1.87 | 0.991 | 13,729 |
| 45 | A2 | `Vel03Pick` | `INSGuitarNylon_StringA_Vel03Pick_A2_01.ogg` | `815a66f75e3bd10a031c29d9596cd145340b1a1c5b245be1d7e8b8051425404c` | 110.252 | +3.96 | 0.990 | 16,954 |
| 47 | B2 | `Vel01Finger` | `INSGuitarNylon_StringA_Vel01Finger_B2_01.ogg` | `ec56cfbdc0659aebb17c17cd3fa38f598f44e158fd7307a630e411398cd2677f` | 123.457 | -0.19 | 0.994 | 15,185 |
| 47 | B2 | `Vel03Pick` | `INSGuitarNylon_StringA_Vel03Pick_B2_01.ogg` | `1b3ea9d3783ae77be4d6dddf7d9936e6329abe0e329eda963c698434c811c590` | 123.718 | +3.46 | 0.984 | 16,993 |
| 49 | Cs3 | `Vel01Finger` | `INSGuitarNylon_StringA_Vel01Finger_Cs3_01.ogg` | `4d200de2a8b9a39be75e0a94a70605a92dd8ff84b84909331479469d5faa3ebf` | 138.344 | -3.10 | 0.989 | 15,138 |
| 49 | Cs3 | `Vel03Pick` | `INSGuitarNylon_StringA_Vel03Pick_Cs3_01.ogg` | `4d05794c0e0ad0d7e4eaf25f836b9095228b15dd0ca5b6ced5de9317eac6ecf4` | 138.758 | +2.07 | 0.992 | 16,162 |
| 50 | D3 | `Vel01Finger` | `INSGuitarNylon_StringD_Vel01Finger_D3_01.ogg` | `ece6dc347e579a9f7c0686596075ee1a45ce425586c9841a597e9518b2ed5b97` | 146.781 | -0.60 | 0.997 | 14,427 |
| 50 | D3 | `Vel03Pick` | `INSGuitarNylon_StringD_Vel03Pick_D3_01.ogg` | `eb2633044c0482bcce2a40f2b5f1c2e45eb655c4d38942212e614853d2195ff8` | 147.119 | +3.38 | 0.994 | 16,217 |
| 52 | E3 | `Vel01Finger` | `INSGuitarNylon_StringD_Vel01Finger_E3_01.ogg` | `bb708d759c86ead11a307da883e07aa81adb99b2f6c63dd9ee9f146529cf5c53` | 164.403 | -4.32 | 0.997 | 13,837 |
| 52 | E3 | `Vel03Pick` | `INSGuitarNylon_StringD_Vel03Pick_E3_01.ogg` | `b3429ec16f81292e4f95106217b3763eb60562f9234e4325f1cd86bcec538b1f` | 164.801 | -0.13 | 0.996 | 14,814 |
| 54 | Fs3 | `Vel01Finger` | `INSGuitarNylon_StringD_Vel01Finger_Fs3_01.ogg` | `02469d96231bb334bbc8d9bd1a036facae393736311d0e204bc0a638c48f3c31` | 185.136 | +1.30 | 0.957 | 15,422 |
| 54 | Fs3 | `Vel03Pick` | `INSGuitarNylon_StringD_Vel03Pick_Fs3_01.ogg` | `6496885a5a72dd4fe6d00c0340e36792fd1796c073a639056b1aa2fe80c846e4` | 185.431 | +4.06 | 0.981 | 16,874 |
| 55 | G3 | `Vel01Finger` | `INSGuitarNylon_StringG_Vel01Finger_G3_01.ogg` | `f02c4b08753e037e03e7445414159ebe515401361fb2a85c185b90f554931d31` | 195.837 | -1.42 | 0.996 | 14,411 |
| 55 | G3 | `Vel03Pick` | `INSGuitarNylon_StringG_Vel03Pick_G3_01.ogg` | `50d4914c68672e1fed11dd6e3c624358018914fed87c33f8103a63187ab4c4f7` | 195.847 | -1.33 | 0.992 | 17,194 |
| 57 | A3 | `Vel01Finger` | `INSGuitarNylon_StringG_Vel01Finger_A3_01.ogg` | `b920b3aa7eb3597acd7a7f1498f082785feb537a548fcf20cb076aee1ebca96c` | 220.430 | +3.38 | 0.999 | 14,591 |
| 57 | A3 | `Vel03Pick` | `INSGuitarNylon_StringG_Vel03Pick_A3_01.ogg` | `5e5efb42203746d1567b2db1d28601cde139f56c688f0c47092cc60e6fd91d56` | 220.876 | +6.88 | 0.999 | 16,604 |
| 59 | B3 | `Vel01Finger` | `INSGuitarNylon_StringB_Vel01Finger_B3_01.ogg` | `dda8784fa36a36decddd7b39e729258755c89f74817bdfc18c842e5b50f02d7c` | 245.991 | -6.68 | 0.998 | 17,162 |
| 59 | B3 | `Vel03Pick` | `INSGuitarNylon_StringB_Vel03Pick_B3_01.ogg` | `fd7c44812f96b61c67686ed045d7463ea880610e59a2006d8f1de38e438be676` | 246.718 | -1.57 | 0.997 | 17,243 |
| 61 | Cs4 | `Vel01Finger` | `INSGuitarNylon_StringB_Vel01Finger_Cs4_01.ogg` | `69ad3f2979339d6fe63e05cbb165880ab1b27048a7cc72a3d8dcebd53cfb09f4` | 275.703 | -9.27 | 0.999 | 17,434 |
| 61 | Cs4 | `Vel03Pick` | `INSGuitarNylon_StringB_Vel03Pick_Cs4_01.ogg` | `38b8283d8ef5ebf8d3b5380a7c3b93de15fc5399ce403ffb0f8a074d2fe1f65a` | 276.558 | -3.91 | 0.997 | 16,897 |
| 64 | E4 | `Vel01Finger` | `INSGuitarNylon_StringHighE_Vel01Finger_E4_01.ogg` | `7743bd063c273a2e9e01252d74352ab86e0fc6d14a8206e9f53d5d2f98db0e65` | 327.877 | -9.22 | 0.999 | 16,885 |
| 64 | E4 | `Vel03Pick` | `INSGuitarNylon_StringHighE_Vel03Pick_E4_01.ogg` | `611560c02d33f4cb2e8ddb043993ceba62e5426c225829569829c9bd92b19541` | 328.056 | -8.27 | 0.998 | 16,863 |
| 67 | G4 | `Vel01Finger` | `INSGuitarNylon_StringHighE_Vel01Finger_G4_01.ogg` | `fb75da29d5b76d90f617a9f5ba5813e0bed4cac8c087741b6f78d5b586d20a30` | 389.498 | -11.06 | 1.000 | 16,845 |
| 67 | G4 | `Vel03Pick` | `INSGuitarNylon_StringHighE_Vel03Pick_G4_01.ogg` | `f3ce46abfb06371204eeffd5a9539803fea877125976a9351fd8174c172d25e2` | 389.555 | -10.81 | 0.999 | 16,222 |
| 70 | As4 | `Vel01Finger` | `INSGuitarNylon_StringHighE_Vel01Finger_As4_01.ogg` | `000a1e8514fb95d2728dc9400acd044e782f3f8c179121f2e2877af8b77a969f` | 460.388 | -21.59 | 0.984 | 15,341 |
| 70 | As4 | `Vel03Pick` | `INSGuitarNylon_StringHighE_Vel03Pick_As4_01.ogg` | `4f9bd83ee8b8eef91b79c5dd0371a467fd90a2bc429ef03be3a79ebed462973b` | 461.086 | -18.96 | 0.999 | 17,434 |
| 73 | Cs5 | `Vel01Finger` | `INSGuitarNylon_StringHighE_Vel01Finger_Cs5_01.ogg` | `0e8bd6827f4c36381b1ed249b7ddab924a6fb77f3add10160093d922423726bd` | 547.797 | -20.63 | 0.997 | 16,914 |
| 73 | Cs5 | `Vel03Pick` | `INSGuitarNylon_StringHighE_Vel03Pick_Cs5_01.ogg` | `66e55ecef33b9710c35c22bb3b1f817912e64b5128e2479782e6fa4cbfeb5f60` | 549.714 | -14.59 | 0.999 | 17,833 |
| 76 | E5 | `Vel01Finger` | `INSGuitarNylon_StringHighE_Vel01Finger_E5_01.ogg` | `57f9c073cd1ee1365857151fb378c9fa452942eaf8a08de7d2a3a7beb12134a8` | 651.333 | -20.93 | 0.957 | 12,320 |
| 76 | E5 | `Vel03Pick` | `INSGuitarNylon_StringHighE_Vel03Pick_E5_01.ogg` | `2ceaa3bd4bc0043d3635625ba76c025a10a27725b6ec5fffe1d5b25b30f2abe4` | 651.528 | -20.41 | 0.999 | 16,032 |

# Terminals

The `term` chunk of a level holds its terminals one after another, without a count. All numbers are big-endian.

In Marathon 1, `term` is a resource that holds plain text instead.

## Terminal

| Offset | Type | Field                                               |
| ------ | ---- | --------------------------------------------------- |
| 0      | u16  | Total size of this terminal, including this header  |
| 2      | u16  | Flags: `0x0001` means that the text is encoded      |
| 4      | i16  | Lines per page; the original Atque always writes 22 |
| 6      | u16  | Number of groups                                    |
| 8      | u16  | Number of style changes                             |

Real files have random values in the other bits of the flags. Ignore them.

The groups (12 bytes each), the style changes (6 bytes each) and the text follow. The text takes up the rest of the size, so a terminal cannot exceed 65535 bytes.

To encode or decode the text, go through it in blocks of 4 bytes and XOR the third byte with `0xFE` and the fourth with `0xED`. XOR each of the 1 to 3 bytes left at the end with `0xFE`.

## Groups

| Offset | Type | Field                                                   |
| ------ | ---- | ------------------------------------------------------- |
| 0      | i16  | Flags: `0x0001` picture on the right, `0x0002` centered |
| 2      | i16  | Type                                                    |
| 4      | i16  | Argument, such as a picture ID or a level number        |
| 6      | i16  | Start of the text                                       |
| 8      | i16  | Length of the text, including the NUL at the end        |
| 10     | i16  | Number of lines when wrapped                            |

| Type | Name                  | Argument | Type | Name     | Argument |
| ---- | --------------------- | -------- | ---- | -------- | -------- |
| 0    | `LOGON`               | Yes      | 9    | `SOUND`  | Yes      |
| 1    | `UNFINISHED`          | No       | 10   | `MOVIE`  | Yes      |
| 2    | `FINISHED`            | No       | 11   | `TRACK`  | Yes      |
| 3    | `FAILED`              | No       | 12   | `PICT`   | Yes      |
| 4    | `INFORMATION`         | No       | 13   | `LOGOFF` | Yes      |
| 5    | `END`                 | No       | 14   | `CAMERA` | Yes      |
| 6    | `INTERLEVEL TELEPORT` | Yes      | 15   | `STATIC` | Yes      |
| 7    | `INTRALEVEL TELEPORT` | Yes      | 16   | `TAG`    | Yes      |
| 8    | `CHECKPOINT`          | Yes      |      |          |          |

Lines in the text end with CR (`0x0D`).

## Style changes

| Offset | Type | Field                                              |
| ------ | ---- | -------------------------------------------------- |
| 0      | i16  | Position in the text, in bytes                     |
| 2      | i16  | Style: 1 bold, 2 italic, 4 underline, or their sum |
| 4      | i16  | Color, 0 to 7                                      |

Each group starts with the plain style and color 0.

Aleph One ignores the other style bits. QuickDraw also has outline (`0x08`) and shadow (`0x10`), but the text format has no codes for them, and they do not occur in the Japanese M1A1 and RubiconX.

The base style of all terminals comes from the game instead. In Marathon.appl, the `finf` resource 128 lists 7 fonts, each with a font ID, a QuickDraw style and a size. The fifth is the font of terminal text (12 points, plain) and the sixth that of its titles (14 points, bold).

## Text format

A split writes one `.term.txt` file per level:

```text
;
#TERMINAL 0
#LOGON 1600
Connecting
#PICT 10007 RIGHT
$BBold$b, $C2color 2$C0
#LOGOFF 1600
#ENDTERMINAL 0
```

- `#TERMINAL` numbers count up from 0.
- `#` and a group name start a group. `PICT` takes `RIGHT` or `CENTER` after its argument.
- `$B`, `$I` and `$U` turn a style on, `$b`, `$i` and `$u` turn it off, and `$C0` to `$C7` set the color.
- A line that starts with `;` is a comment.
- A `#PICT` with `CENTER` must not have text: Aleph One would loop forever.

## Decisions

- Positions and lengths count bytes in the game's encoding, so they are calculated after converting from UTF-8.
- The second byte of a Shift_JIS character is `0x40` or higher. It can never be mistaken for `#`, `$`, `;`, CR or NUL, so the codes can be found in the bytes.
- Japanese text is converted with the Shift_JIS of `encoding_rs`, which is the variant used by Windows. Besides JIS X 0208, it includes the NEC and IBM characters. The Japanese Marathon RubiconX has a few of them, such as `㍻`, in its deliberately garbled text. All 406 terminals of the Japanese M1A1 and RubiconX come back as the same bytes.
- A few characters have two common Unicode forms, such as the wave dash `〜` that macOS types and the `～` of Windows. Merging accepts both.
- A split must report style bits other than bold, italic and underline, because editing the text would lose them.
- Aleph One uses the stored number of lines for scrolling and does not recalculate it for Marathon 2 and Infinity maps. The original Atque counts 7 pixels for an ASCII character and does not support Japanese. Atque-rs counts 7 pixels for each byte, so 14 for a full-width character. This matches 95% of the Japanese groups in RubiconX and 90% in M1A1. Where lines may break in Japanese text is still to be checked against Aleph One.
- A split does not write the lines per page, unknown flags or the original number of lines, so merging the text cannot restore the same bytes. The original `term` chunk is therefore kept in the `.sceA` file and used when the text has not changed. Otherwise the chunk is built from the text.

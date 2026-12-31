# MacBinary and Resources

A scenario file for Aleph One is usually a MacBinary II file: the data fork holds the WAD, and the resource fork holds pictures, sounds and text. An images file has the same resources, either in a resource fork or, as in the Windows 95 version, in a WAD. All numbers are big-endian.

## MacBinary II header (128 bytes)

| Offset | Type    | Field                                      |
| ------ | ------- | ------------------------------------------ |
| 0      | u8      | Always 0                                   |
| 1      | u8      | Length of the file name, up to 63          |
| 2      | u8 × 63 | File name                                  |
| 65     | u32     | File type, such as `sceA`                  |
| 69     | u32     | Creator, such as `26.A`                    |
| 73     | u8      | Finder flags, high byte                    |
| 74     | u8      | Always 0                                   |
| 75     | u8 × 8  | Position, folder and protection; 0         |
| 83     | u32     | Size of the data fork                      |
| 87     | u32     | Size of the resource fork                  |
| 91     | u32     | Creation time, in seconds since 1904-01-01 |
| 95     | u32     | Modification time                          |
| 99     | u16     | Length of the comment                      |
| 101    | u8      | Finder flags, low byte                     |
| 102    | u8 × 18 | Unused here                                |
| 120    | u16     | Size of a secondary header, normally 0     |
| 122    | u8 × 2  | Version and minimum version, both 129      |
| 124    | u16     | CRC-16 of bytes 0 to 123                   |
| 126    | u8 × 2  | Unused                                     |

The CRC uses the polynomial `0x1021` with the initial value 0, high bit first. The data fork follows the header, then the resource fork. Each is padded with zeros to a multiple of 128 bytes.

A file is MacBinary if bytes 0 and 74 are 0, the name length and the minimum version are in range, and the CRC matches. Any other file is read as a bare data fork.

## Resource fork

The fork starts with four u32 values: the offset of the data, the offset of the map, the size of the data and the size of the map. Offsets count from the start of the fork. The data normally starts at 256.

| Part       | Layout                                                                                          |
| ---------- | ----------------------------------------------------------------------------------------------- |
| Data       | For each resource: u32 size, then the bytes                                                     |
| Map        | 24 bytes of header copy and system fields, u16 offset of the type list, u16 offset of the names |
| Type list  | u16 number of types − 1, then the type entries                                                  |
| Type entry | u32 type, u16 number of resources − 1, u16 offset of its references from the type list          |
| Reference  | i16 ID, i16 offset of the name or −1, u8 attributes, u24 offset in the data, u32 reserved       |
| Name       | u8 length, then the bytes                                                                       |

Offsets in the data have 24 bits, so a resource fork can hold only 16 MiB.

## Resource types

| Type           | Content                                                                    | File from a split      |
| -------------- | -------------------------------------------------------------------------- | ---------------------- |
| `PICT`         | QuickDraw picture                                                          | `.png`, `.jpg`, `.pct` |
| `pict`         | Windows 95: rectangle, i16 depth (8 or 16), raw pixels; colors from `clut` | `.bmp`                 |
| `clut`         | Color table                                                                | `.act`                 |
| `snd `         | Sound                                                                      | `.wav`                 |
| `TEXT`, `text` | Text; `text` in Windows 95                                                 | `.txt`                 |
| `term`         | Marathon 1 terminal text                                                   | `.txt`                 |
| `STR#`         | u16 count, then strings with a u8 length                                   | See the decisions      |
| All others     | Unknown                                                                    | `.bin`                 |

### PICT

A picture is an unused u16, the frame rectangle (i16 top, left, bottom, right), then opcodes aligned to 2 bytes. It ends with `0x00FF`. These opcodes draw images:

| Opcode             | Content                                                             |
| ------------------ | ------------------------------------------------------------------- |
| `0x0098`, `0x0099` | Indexed image of 1, 2, 4 or 8 bits; `0x0099` has a clipping region  |
| `0x009A`, `0x009B` | Direct color image of 16 or 32 bits; `0x009B` has a clipping region |
| `0x8200`           | QuickTime image; only the `jpeg` codec is supported                 |

Other opcodes are skipped. The common ones have this much data:

| Bytes  | Opcodes                                                                       |
| ------ | ----------------------------------------------------------------------------- |
| 0      | `0x0000`, `0x0011`, `0x001C`, `0x001E`, `0x0038`–`0x003C`, `0x02FF`           |
| 2      | `0x0003`–`0x0005`, `0x0008`, `0x000D`, `0x0015`, `0x0016`, `0x0023`, `0x00A0` |
| 4      | `0x0006`, `0x0007`, `0x000B`, `0x000C`, `0x000E`, `0x000F`, `0x0021`          |
| 6      | `0x001A`, `0x001B`, `0x001D`, `0x001F`, `0x0022`                              |
| 8      | `0x0002`, `0x0009`, `0x000A`, `0x0010`, `0x0020`, `0x0030`–`0x0034`           |
| 24     | `0x0C00`                                                                      |
| Varies | `0x0001`: u16 size that includes itself; `0x00A1`: u16 kind, u16 size, data   |

- An image has its own source and destination rectangles. They need not match the frame: some scenarios rely on this for pictures that fill the terminal, so do not crop to the frame.
- Rows shorter than 8 bytes are not compressed. Others use PackBits, with a u8 row size, or u16 if a row is longer than 250 bytes. The value −128 is skipped.
- PackBits works on 16-bit units for 16-bit images. In 32-bit images each row holds all red, then all green, then all blue bytes.
- In images below 8 bits, the highest bits are the leftmost pixel.
- To skip an unknown opcode: `0x0300` to `0x7FFF` has twice its high byte of data, `0x8000` to `0x80FF` has none, and higher ones have a u32 size.
- A `.pct` file is the resource after 512 zero bytes.

### clut

There are two layouts. The Windows 95 one is always 1542 bytes: u16 count, 4 unknown bytes, then 256 colors of three u16. The Mac OS one is u32 seed, u16 flags, u16 count − 1, then entries of a u16 index and three u16. If the flag `0x8000` is set, ignore the index and use the order.

An `.act` file has 256 colors of three bytes, a u16 count and a u16 transparent color.

### snd

The format 1 starts with u16 1, a u16 count and 6 bytes for each data type. The format 2 starts with u16 2 and 2 more bytes. Both continue with a u16 count of commands of 8 bytes. The command `0x8051` gives the offset of the sound header in its last u32.

| Byte 20 of the header | Content                                          |
| --------------------- | ------------------------------------------------ |
| `0x00`                | 8-bit mono, unsigned                             |
| `0xFF`                | 8-bit unsigned or 16-bit signed, mono or stereo  |
| `0xFE`                | As above, but 8-bit is signed; only codec `twos` |

The sample rate is a 16.16 fixed point number at offset 8.

## Decisions

- Resources that have not changed keep their bytes. The attributes are not kept, because the games do not use them. The original Atque always writes `clut` in the Windows 95 layout.
- Pictures are written as `.png`: an 8-bit `PICT` as an indexed PNG with its own color table, and a 16-bit or 32-bit one as a full color PNG. Merging an indexed PNG gives an 8-bit `PICT` again, and a `clut` with the same number gets the same colors. A picture that an editor saves in full color becomes a 32-bit `PICT`. Transparent pixels are an error. The original Atque cannot merge `.png` files.
- The PNG also holds the original `PICT` in the private chunk `aqPT`, which editors have to drop when they change the picture. A merge uses it only if its pixels are the same as those of the PNG, so that unchanged pictures keep their bytes.
- All 51 `clut` resources in the Japanese M1A1 and RubiconX have only black. The pictures still have their colors, because each 8-bit `PICT` has its own color table, and Aleph One does not use the `clut` in true color.
- A terminal picture can be wider than the frame in its header. The Cinemascope tool, made for Trojan - Legacy, writes a frame of 307 × 266 into a picture of 614 × 266, so that it covers the whole terminal. Aleph One draws a picture at full width if its pixels are 614 wide and the frame has another width. A split must not take the frame for the size of the picture, and `atque.toml` lists the numbers of these pictures, as in `cinemascope = [201, 210]`, because a PNG cannot hold the frame. Adding or removing a number changes the frame.
- When a scenario is merged, or saved after editing its terminals, pictures get a frame of 307 pixels on their own if they are 614 pixels wide and a `#PICT` without `CENTER` shows them. Only the frame changes. Without it, Aleph One shrinks them to half of the terminal. JPEG files stay as they are. `cinemascope` in `atque.toml` is only needed for other pictures.
- A merge can also embed the PNG files. Aleph One 1.12b1 cannot read a PNG file that is the whole data of a `PICT`, so the file goes into the QuickTime image of a `PICT` (`0x8200`). The codec must be `jpeg`, because Aleph One accepts no other, but its image library then tells the format by the content. A loader made from the source code of Aleph One showed the same pixels as for the original pictures, except for a difference of one step in a 16-bit picture because of rounding.
- A Cinemascope picture is never embedded: Aleph One would cut a QuickTime image at the frame. It becomes a bitmap instead.
- References are found by the offset in the type entry, not by assuming that they follow each other.
- The limit of 16 MiB is checked with the sizes included. The original Atque checks for 32 MiB, which the 24-bit offsets cannot address.
- `STR#` is written as UTF-8 text (`.txt`) with one string per line. Line breaks and backslashes inside a string are written as `\r`, `\n` and `\\`. The original Atque writes `STR#` as an unknown type (`.bin`), so it cannot merge this text. Only the text file is UTF-8: inside the scenario, Japanese strings stay in Shift_JIS, and merging converts them back. A string can have up to 255 bytes, which is 127 full-width characters; a longer one is an error that names the line. A `STR#` that cannot be converted is written unchanged as `.bin`, and the split reports it.
- A JPEG file is stored unchanged in the QuickTime image of a `PICT`. A split writes it as `.jpg` only if a merge gives the same resource again.
- A new `clut` has the Windows 95 layout in a WAD and the Mac OS layout in a resource fork.
- A `.wav` file can have 8, 16, 24 or 32 bits, or 32-bit floating point samples. Those with more than 16 bits are stored with 16.
- A WAV file cannot hold everything in a `snd `, such as a sample rate with a fraction. In that case it also holds the original resource in the chunk `aqSN`, which a merge uses if the samples have not changed. An edited sound keeps the exact rate.

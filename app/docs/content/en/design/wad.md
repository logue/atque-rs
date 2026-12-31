# WAD Files

A Marathon 2 / Infinity / Aleph One map is a WAD: a set of numbered levels, each holding tagged chunks. All numbers are big-endian, and all offsets count from the start of the WAD, which is the start of the data fork in a MacBinary file.

## File header (128 bytes)

| Offset | Type    | Field                                                         |
| ------ | ------- | ------------------------------------------------------------- |
| 0      | i16     | Version: 0, 1 (directory), 2 (overlays) or 4 (Infinity)       |
| 2      | i16     | Data version: 0 for Marathon and physics, 1 for Marathon 2    |
| 4      | u8 × 64 | File name, NUL-terminated                                     |
| 68     | u32     | Checksum                                                      |
| 72     | i32     | Offset of the directory                                       |
| 76     | i16     | Number of levels                                              |
| 78     | i16     | Size of the level data in a directory entry: 0 or 74          |
| 80     | i16     | Size of a chunk header, normally 16                           |
| 82     | i16     | Size of a directory entry without the level data, normally 10 |
| 84     | u32     | Checksum of the parent file, or 0                             |
| 88     | u8 × 40 | Unused                                                        |

In versions 0 and 1, ignore the two size fields: a chunk header is 12 bytes and a directory entry is 8 bytes.

The checksum is the common CRC-32 (polynomial `0xEDB88320`, initial value and final XOR `0xFFFFFFFF`) of the whole file, calculated with the checksum field set to 0.

## Directory

Each entry is followed by its level data, if the header gives a size for it.

| Offset | Type    | Field                                                         |
| ------ | ------- | ------------------------------------------------------------- |
| 0      | i32     | Offset of the level                                           |
| 4      | i32     | Size of the level, including the chunk headers                |
| 8      | i16     | Level index; missing in 8-byte entries, which count up from 0 |
| 10     | i16     | Mission flags                                                 |
| 12     | i16     | Environment flags                                             |
| 14     | i32     | Entry point flags                                             |
| 18     | u8 × 66 | Level name, NUL-terminated                                    |

The name here is the one shown in the level selection. It can differ from the name in the `Minf` chunk.

Some old merge tools wrote the last entry 2 bytes short. Accept that when reading.

## Chunks

| Offset | Type | Field                                                                 |
| ------ | ---- | --------------------------------------------------------------------- |
| 0      | u32  | Tag, four characters                                                  |
| 4      | i32  | Offset of the next chunk header from the start of the level; 0 is end |
| 8      | i32  | Size of the data                                                      |
| 12     | i32  | Patch offset, normally 0; missing in 12-byte headers                  |

The data follows the header. These tags matter to Atque-rs:

| Tag                                    | Content                         | Handling             |
| -------------------------------------- | ------------------------------- | -------------------- |
| `Minf`                                 | Map info; marks a level         | Read, kept unchanged |
| `term`                                 | Terminals                       | Text file            |
| `MNpx`, `FXpx`, `PRpx`, `PXpx`, `WPpx` | Physics model                   | Separate WAD         |
| `ShPa`, `SnPa`                         | Shapes and sounds patch         | Separate file        |
| `MMLS`, `LUAS`                         | MML and Lua scripts             | Separate files       |
| `medi`                                 | Liquids                         | Kept unchanged       |
| All others                             | Geometry, objects, lights, etc. | Kept unchanged       |

A directory entry whose chunks do not include `Minf` is not a level. The Windows 95 version stores resources this way: the index is the resource ID and the tag is the resource type.

### Minf (88 bytes)

| Offset | Type    | Field                      |
| ------ | ------- | -------------------------- |
| 0      | i16     | Environment (texture set)  |
| 2      | i16     | Physics model              |
| 4      | i16     | Song                       |
| 6      | i16     | Mission flags              |
| 8      | i16     | Environment flags          |
| 10     | u8 × 8  | Unused                     |
| 18     | u8 × 66 | Level name, NUL-terminated |
| 84     | u32     | Entry point flags          |

### medi (32 bytes per liquid)

| Offset | Type    | Field                                      |
| ------ | ------- | ------------------------------------------ |
| 0      | i16     | Type                                       |
| 2      | u16     | Flags                                      |
| 4      | i16     | Light that controls the height             |
| 6      | i16     | Direction of the current                   |
| 8      | i16     | Strength of the current                    |
| 10     | i16     | Low tide                                   |
| 12     | i16     | High tide                                  |
| 14     | i16 × 2 | Texture origin                             |
| 18     | i16     | Height                                     |
| 20     | i32     | Minimum light intensity, 16.16 fixed point |
| 24     | u16     | Texture (shape descriptor)                 |
| 26     | i16     | Transfer mode                              |
| 28     | u8 × 4  | Unused                                     |

The types are 0 water, 1 lava, 2 goo, 3 sewage and 4 Jjaro. Aleph One sets the texture from the type while the game runs; in the files checked, it is always `0xFFFF`.

A level can mix types, even ones that belong to another texture set: levels 19 and 64 of Marathon RubiconX have both lava and goo. Never check the type against the environment, and never drop or change a liquid because of it.

### MMLS and LUAS

A u16 count, then for each script: u32 flags (0), a 66-byte NUL-terminated name, a u32 size and the script itself.

## Decisions

- Chunk data is kept as bytes, including chunks that Atque-rs does not know.
- Chunk order, duplicate tags and empty chunks are kept as read. The original Atque sorts chunks into a fixed order and drops empty ones.
- Every offset and size is checked against the file before use. A chunk offset that does not move forward is an error, because it could loop forever.
- New files are written as version 4. A file with a single level and no level data is version 2, as in the original Atque.

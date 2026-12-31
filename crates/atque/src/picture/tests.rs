use super::*;
use PictureMode::{Embed, Legacy};

/// Makes a picture with runs and changing pixels.
fn picture(width: usize, height: usize, direct: bool) -> Picture {
    let value = |i: usize| if i % 40 < 20 { 3 } else { (i * 7 % 256) as u8 };
    let count = width * height;
    let palette = (0..=255).map(|i| [i, 255 - i, i / 2]).collect();
    Picture {
        width,
        height,
        pixels: if direct {
            Pixels::Direct((0..count).map(|i| [value(i), value(i + 1), 9]).collect())
        } else {
            Pixels::Indexed {
                palette,
                indices: (0..count).map(value).collect(),
            }
        },
        cinemascope: false,
    }
}

/// Removes the original resource, as an editor does.
fn edited(file: &[u8]) -> Vec<u8> {
    let (picture, _) = png::read(file).unwrap();
    let mut file = png::write(&picture, &[]).unwrap();
    let position = file.windows(4).position(|tag| tag == b"aqPT").unwrap();
    file.drain(position - 4..position + 8);
    file
}

#[test]
fn pictures_survive_writing() {
    for direct in [false, true] {
        for (width, height) in [(1, 1), (3, 2), (7, 3), (8, 1), (251, 2), (640, 4)] {
            let picture = picture(width, height, direct);
            let resource = pict::write(&picture).unwrap();
            assert_eq!(pict::read(&resource).unwrap().0, picture, "{width}");
        }
    }
    assert!(pict::write(&picture(0x4000, 1, false)).is_err());
}

#[test]
fn unchanged_pictures_keep_their_bytes() {
    let mut resource = pict::write(&picture(40, 3, false)).unwrap();
    // Real files have 0 in the unused size.
    resource[..2].fill(0);
    let file = to_png(&resource).unwrap();
    assert!(!file.cinemascope);
    let merged = from_png(&file.data, false, None, Legacy).unwrap();
    assert_eq!(merged.data, resource);
    assert!(merged.new_palette.is_none());

    let merged = from_png(&edited(&file.data), false, None, Legacy).unwrap();
    assert_ne!(merged.data, resource);
    assert_eq!(pict::read(&merged.data).unwrap().0, picture(40, 3, false));
    assert_eq!(merged.new_palette.unwrap().len(), 256);
}

#[test]
fn embedded_files_are_not_changed() {
    let resource = pict::write(&picture(40, 3, false)).unwrap();
    let png = to_png(&resource).unwrap();
    assert_eq!(png.mode, Legacy);
    let file = png::without_original(&png.data);
    let embedded = from_png(&png.data, false, Some(Embed), Legacy).unwrap();
    assert!(embedded.new_palette.is_none(), "the picture is not edited");
    let position = embedded.data.len() - 2 - file.len().next_multiple_of(2);
    assert_eq!(embedded.data[position..][..file.len()], file);

    // A split gives the same file, and a merge the same resource.
    let png = to_png(&embedded.data).unwrap();
    assert_eq!(png.mode, Embed);
    assert_eq!(png::without_original(&png.data), file);
    assert!(png::read(&png.data).is_ok());
    let copy = |mode, default| from_png(&png.data, false, mode, default).unwrap().data;
    assert_eq!(copy(None, Legacy), embedded.data);
    assert_eq!(copy(Some(Embed), Legacy), embedded.data);
    assert_eq!(copy(Some(Legacy), Embed), resource);

    // An edited file follows the default.
    let edited = from_png(&file, false, None, Embed).unwrap();
    assert_eq!(edited.data, embedded.data);
    assert!(edited.new_palette.is_some());
}

#[test]
fn cinemascope_pictures_are_never_embedded() {
    let file = to_png(&pict::write(&picture(614, 2, true)).unwrap()).unwrap();
    let resource = from_png(&file.data, true, Some(Embed), Embed).unwrap().data;
    let (picture, embedded) = pict::read(&resource).unwrap();
    assert!(picture.cinemascope && embedded.is_none());
}

#[test]
fn outdated_originals_are_not_used() {
    let resource = pict::write(&picture(40, 3, false)).unwrap();
    let mut other = picture(40, 3, false);
    if let Pixels::Indexed { indices, .. } = &mut other.pixels {
        indices[5] = 77;
    }
    let file = png::write(&other, &resource).unwrap();
    let merged = from_png(&file, false, None, Legacy).unwrap();
    assert_eq!(pict::read(&merged.data).unwrap().0, other);
}

#[test]
fn cinemascope_keeps_the_narrow_frame() {
    let mut wide = picture(614, 2, true);
    wide.cinemascope = true;
    let resource = pict::write(&wide).unwrap();
    assert_eq!(resource[2..10], [0, 0, 0, 0, 0, 2, 1, 51]);
    let file = to_png(&resource).unwrap();
    assert!(file.cinemascope);
    assert_eq!(
        from_png(&file.data, true, None, Legacy).unwrap().data,
        resource
    );
    assert_eq!(
        from_png(&edited(&file.data), true, None, Legacy)
            .unwrap()
            .data,
        resource,
        "an edited picture"
    );

    // Turning it on or off changes the frame of an unedited picture.
    let normal = from_png(&file.data, false, None, Legacy).unwrap().data;
    assert_eq!(normal[8..10], [2, 102]);
    let file = to_png(&normal).unwrap();
    assert_eq!(
        from_png(&file.data, true, None, Legacy).unwrap().data,
        resource
    );

    let narrow = to_png(&pict::write(&picture(307, 2, true)).unwrap()).unwrap();
    assert!(from_png(&narrow.data, true, None, Legacy).is_err());
}

/// Encodes a PNG file with one row.
fn png_file(color: ::png::ColorType, depth: ::png::BitDepth, width: u32, data: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut file, width, 1);
    encoder.set_color(color);
    encoder.set_depth(depth);
    if color == ::png::ColorType::Indexed {
        encoder.set_palette(&[1, 1, 1, 2, 2, 2, 3, 3, 3][..]);
    }
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn files_of_editors_are_read() {
    use ::png::{BitDepth::*, ColorType::*};
    let colors = |file: &[u8]| -> Result<Vec<u8>> {
        let (picture, _) = png::read(file)?;
        Ok(picture.colors().map(|color| color[0]).collect())
    };
    let rgba = [5, 6, 7, 255, 8, 9, 10, 255];
    assert_eq!(colors(&png_file(Rgba, Eight, 2, &rgba)), Ok(vec![5, 8]));
    let gray = png_file(Grayscale, One, 2, &[0x40]);
    assert_eq!(colors(&gray), Ok(vec![0, 255]));
    let deep = png_file(Rgb, Sixteen, 1, &[4, 99, 5, 99, 6, 99]);
    assert_eq!(colors(&deep), Ok(vec![4]));
    let indexed = png_file(Indexed, Two, 3, &[0b0001_1000]);
    assert_eq!(colors(&indexed), Ok(vec![1, 2, 3]));

    let missing_color = png_file(Indexed, Two, 1, &[0xC0]);
    assert!(colors(&missing_color).is_err());
    let transparent = png_file(GrayscaleAlpha, Eight, 1, &[5, 254]);
    assert!(colors(&transparent).is_err());
    assert!(colors(b"BM").is_err());
}

#[test]
fn other_pictures_are_not_converted() {
    let resource = pict::write(&picture(8, 2, false)).unwrap();
    let mut scaled = resource.clone();
    scaled[9] = 16;
    assert!(matches!(to_png(&scaled), Err(Error::Unsupported(_))));
    // A line instead of the clipping region.
    let mut line = resource;
    line[41] = 0x20;
    assert!(matches!(to_png(&line), Err(Error::Unsupported(_))));
}

#[test]
fn damaged_pictures_do_not_panic() {
    let small = |direct| pict::write(&picture(9, 2, direct)).unwrap();
    let file = to_png(&small(true)).unwrap().data;
    let embedded = from_png(&file, false, Some(Embed), Embed).unwrap().data;
    for resource in [small(false), small(true), embedded] {
        for index in 0..resource.len() {
            for value in [0, 1, 2, 0x7F, 0x80, 0xFF] {
                let mut damaged = resource.clone();
                damaged[index] = value;
                let _ = to_png(&damaged);
            }
            assert!(pict::read(&resource[..index]).is_err());
        }
    }
}

#[test]
fn color_tables_keep_their_layout() {
    let palette = [[1, 2, 3], [4, 5, 6]];
    let windows = write_clut(&[0; 1542], &palette);
    assert_eq!(windows.len(), 1542);
    assert_eq!(windows[..13], [1, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4]);
    let mac = write_clut(&[0; 16], &palette);
    assert_eq!(mac[4..18], [0, 0, 0, 1, 0, 0, 1, 1, 2, 2, 3, 3, 0, 1]);
}

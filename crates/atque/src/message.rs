//! Messages for the user in other languages than English.
//!
//! The English text is the one of `Display`, and the key of the translations.

use crate::Error;
use crate::scenario::{Warning, WarningKind};

/// Languages of the messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    /// The same text as `Display`.
    #[default]
    English,
    /// Japanese
    Japanese,
}

impl Error {
    /// Returns what is wrong, as a sentence for the user.
    ///
    /// # Arguments
    ///
    /// * `language` - Language of the sentence. The names of files and the text
    ///   in them stay as they are.
    ///
    /// # Examples
    ///
    /// ```
    /// use atque::{Error, Language};
    ///
    /// let error = Error::UnsupportedVersion(9);
    /// assert_eq!(error.message(Language::English), "unsupported WAD version 9");
    /// assert_eq!(
    ///     error.message(Language::Japanese),
    ///     "WADのバージョン9には対応していません。"
    /// );
    /// ```
    #[must_use]
    pub fn message(&self, language: Language) -> String {
        if language == Language::English {
            return self.to_string();
        }
        match self {
            Self::OutOfBounds(part) => {
                let part = japanese(part);
                format!("ファイルが壊れています。{part}がファイルの範囲に収まっていません。")
            }
            Self::UnsupportedVersion(version) => {
                format!("WADのバージョン{version}には対応していません。")
            }
            Self::Invalid(reason) => japanese(reason).to_owned(),
            Self::TooLarge(what) => {
                format!("{}が、ファイル形式の上限を超えています。", japanese(what))
            }
            Self::Undecodable { encoding, offset } => {
                // The offset counts from 0.
                let number = offset + 1;
                format!("{number}バイト目が{encoding}の文字ではありません。")
            }
            Self::Unencodable { line, column, .. } => {
                let text = self.message_without_place(language);
                format!("{line}行目の{column}文字目：{text}")
            }
            Self::StringTooLong {
                line,
                length,
                limit,
            } => {
                format!("{line}行目：文字列が{length}バイトあります。上限は{limit}バイトです。")
            }
            Self::InvalidEscape { line, column } => {
                format!(
                    "{line}行目の{column}文字目：「\\」の使い方が正しくありません。\
                     「\\」という文字は「\\\\」と書いてください。"
                )
            }
            Self::TerminalSyntax { line, .. } => {
                format!("{line}行目：{}", self.message_without_place(language))
            }
            Self::Unsupported(what) => {
                format!("{}にはまだ対応していません。", japanese(what))
            }
            Self::File { path, source } => format!("{path}：{}", source.message(language)),
        }
    }

    /// Returns the [`message`](Self::message) of a mistake in a terminal without
    /// its line and column.
    pub(crate) fn message_without_place(&self, language: Language) -> String {
        match (self, language) {
            (Self::TerminalSyntax { reason, .. }, Language::English) => (*reason).to_owned(),
            (Self::TerminalSyntax { reason, .. }, Language::Japanese) => {
                japanese(reason).to_owned()
            }
            (
                Self::Unencodable {
                    encoding,
                    character,
                    ..
                },
                _,
            ) => match language {
                Language::English => format!("{character:?} does not exist in {encoding}"),
                Language::Japanese => {
                    let character = character.escape_debug();
                    format!("「{character}」は{encoding}にない文字です。")
                }
            },
            _ => self.message(language),
        }
    }
}

impl Warning {
    /// Returns the file and what to know about it, as a sentence for the user.
    ///
    /// # Arguments
    ///
    /// * `language` - Language of the sentence.
    #[must_use]
    pub fn message(&self, language: Language) -> String {
        match language {
            Language::English => self.to_string(),
            Language::Japanese => format!("{}：{}", self.path, self.kind.message(language)),
        }
    }
}

impl WarningKind {
    /// Returns what to know, without the file, as a sentence for the user.
    ///
    /// # Arguments
    ///
    /// * `language` - Language of the sentence.
    #[must_use]
    pub fn message(&self, language: Language) -> String {
        if language == Language::English {
            return self.to_string();
        }
        match self {
            WarningKind::NotConverted(error) => format!(
                "変換できないため、元の形式のまま書き出しました。理由：{}",
                error.message(language)
            ),
            WarningKind::IncompleteTerminals(numbers) => {
                let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
                let numbers = numbers.join("、");
                format!(
                    "次の番号のターミナルには、テキストで表せない情報があります。\
                     編集するとその情報は失われます：{numbers}"
                )
            }
            WarningKind::NotAMap => "Marathon 2以降のマップではありません。".to_owned(),
            WarningKind::Lost(what) => format!("{}は保存できません。", japanese(what)),
            WarningKind::Ignored => "シナリオのファイルではないため、無視しました。".to_owned(),
            WarningKind::MissingFile(name) => {
                format!("{name}ファイルがないため、.sceAファイルにあるデータを使いました。")
            }
            WarningKind::UnknownEncoding(name) => {
                format!(
                    "コメントで指定された文字コード「{name}」には対応していないため、無視しました。"
                )
            }
            WarningKind::OtherEncoding(declared, used) => {
                format!("コメントで指定された文字コードは{declared}ですが、{used}を使いました。")
            }
            WarningKind::StoredInWad => {
                "リソースフォークに収まらないため、WADに保存しました。".to_owned()
            }
        }
    }
}

/// Translates a fixed part of a message.
///
/// The reasons of [`Error::Invalid`] and [`Error::TerminalSyntax`] become
/// sentences, all others nouns.
///
/// # Returns
///
/// The translation, or the English text if there is none.
fn japanese(text: &'static str) -> &'static str {
    match text {
        // Parts of a file
        "MacBinary header" => "MacBinaryのヘッダー",
        "WAD header" => "WADのヘッダー",
        "chunk" => "チャンク",
        "chunk header" => "チャンクのヘッダー",
        "color table" => "カラーテーブル",
        "colors" => "カラーテーブルの色",
        "data fork" => "データフォーク",
        "directory" => "ディレクトリ",
        "directory entry" => "ディレクトリの項目",
        "file" => "ファイル",
        "file name" => "ファイル名",
        "format of the sound" => "サウンドの形式",
        "length of the sound" => "サウンドの長さ",
        "level" => "レベル",
        "level data" => "レベルのデータ",
        "list of resource names" => "リソース名の一覧",
        "list of resources" => "リソースの一覧",
        "map info" => "マップ情報",
        "name of more than 65 bytes" => "名前の長さ（65バイトまで）",
        "name of the scenario" => "シナリオの名前",
        "next chunk" => "次のチャンク",
        "number of levels" => "レベルの数",
        "number of scripts" => "スクリプトの数",
        "patch of more than 4 MiB" => "パッチのサイズ（4 MiBまで）",
        "picture" => "画像",
        "picture data" => "画像のデータ",
        "resource" => "リソース",
        "resource data" => "リソースのデータ",
        "resource fork" => "リソースフォーク",
        "resource header" => "リソースのヘッダー",
        "resource map" => "リソースマップ",
        "resource name" => "リソース名",
        "sample rate of the sound" => "サウンドのサンプリング周波数",
        "script" => "スクリプト",
        "size of the picture" => "画像のサイズ",
        "sound data" => "サウンドのデータ",
        "string list" => "文字列リスト",
        "terminal" => "ターミナル",
        "terminal text" => "ターミナルのテキスト",

        // Formats that cannot be read yet
        "QuickTime pictures without a PNG file" => "PNGファイルを含まないQuickTimeの画像",
        "color tables with more than the colors of an .act file" => {
            ".actファイルに収まらない情報があるカラーテーブル"
        }
        "compressed BMP files" => "圧縮されたBMPファイル",
        "compressed WAV files" => "圧縮されたWAVファイル",
        "compressed sounds" => "圧縮されたサウンド",
        "files of this type" => "この種類のファイル",
        "pictures of version 1" => "バージョン1のPICT",
        "pictures that are cropped or scaled" => "切り抜きや拡大・縮小を指定した画像",
        "pictures with a mask" => "マスクのある画像",
        "pictures with a transfer mode" => "転送モードを指定した画像",
        "pictures with drawing commands" => "描画命令を含む画像",
        "pictures with several parts or a mask" => "複数の部分に分かれた画像やマスクのある画像",
        "pictures without a bitmap" => "ビットマップのない画像",
        "sounds with more than two channels" => "3チャンネル以上のサウンド",
        "sounds with samples elsewhere" => "波形データが別の場所にあるサウンド",
        "sounds with this sample size" => "このビット数のサウンド",
        "sounds without samples" => "波形データのないサウンド",

        // Things that a split loses
        "flags in the directory" => "ディレクトリのフラグ",
        "the incomplete character at the end of the name in the level selection" => {
            "レベル選択画面での名前の末尾にある、途中で切れた文字"
        }
        "the name in the level selection" => "レベル選択画面での名前",
        "the name of the resource" => "リソースの名前",

        // Contradictions in a scenario
        "chunks overlap" => "ファイルが壊れています。チャンクが重なっています。",
        "color table with more than 256 colors" => {
            "ファイルが壊れています。カラーテーブルの色が256色を超えています。"
        }
        "data after the last string of a list" => {
            "文字列リストの最後の文字列の後に、余分なデータがあります。"
        }
        "entry size in header" => {
            "ファイルが壊れています。ヘッダーにある項目のサイズが正しくありません。"
        }
        "level data differs in size" => "レベルごとにデータのサイズが異なります。",
        "levels overlap" => "ファイルが壊れています。レベルが重なっています。",
        "line feed in a terminal of Marathon" => {
            "ターミナルのテキストに、改行コードのLFが含まれています。"
        }
        "negative size in header" => "ファイルが壊れています。ヘッダーにあるサイズが負の値です。",
        "picture without a palette" => "画像にパレットがありません。",
        "picture without an area" => "画像の幅か高さが0です。",
        "resources overlap" => "ファイルが壊れています。リソースが重なっています。",
        "rows of a picture are too short" => {
            "ファイルが壊れています。画像の1行分のデータが足りません。"
        }
        "size of the medi chunk" => {
            "ファイルが壊れています。mediチャンクのサイズが正しくありません。"
        }
        "terminal group type" => "ターミナルに不明な種類のグループがあります。",
        "terminal size" => "ファイルが壊れています。ターミナルのサイズが正しくありません。",
        "text that does not survive a conversion" => {
            "UTF-8に変換すると、元のデータに戻せないテキストです。"
        }
        "this version has no patch offsets" => {
            "このバージョンのWADには、パッチのオフセットを保存できません。"
        }
        "this version needs consecutive levels" => {
            "このバージョンのWADでは、レベルの番号を0からの連番にする必要があります。"
        }
        "not a map for Marathon 2 or later" => {
            "Marathon 2以降のマップではないため、ターミナルを編集できません。"
        }
        "no level with this number" => "この番号のレベルはありません。",
        "two levels with the same number" => "同じ番号のレベルが2つあります。",
        "two parts with the same type and number" => "同じ種類と番号のデータが2つあります。",
        "unknown color depth of a picture" => "画像の色数の形式が不明です。",
        "unknown format of a sound" => "サウンドの形式が不明です。",
        "unknown header of a sound" => "サウンドのヘッダーの形式が不明です。",

        // Mistakes in a scenario folder
        "a Cinemascope picture cannot be a JPEG file" => {
            "Cinemascopeの画像にJPEGファイルは使えません。PNGファイルを使ってください。"
        }
        "a Cinemascope picture must be 614 pixels wide" => {
            "Cinemascopeの画像は、幅を614ピクセルにしてください。"
        }
        "a picture cannot have transparent pixels" => {
            "透明や半透明の画素は使えません。不透明な画像にしてください。"
        }
        "a resource in the WAD cannot have the number of a level" => {
            "WADに保存するリソースに、レベルと同じ番号は使えません。"
        }
        "cinemascope lists a number without a picture file" => {
            "cinemascopeに、画像ファイルのない番号があります。"
        }
        "file without a level" => "結合できるレベルやデータがありません。",
        "incomplete physics model" => "物理モデルのデータがそろっていません。",
        "level folder without a .sceA file" => "レベルのフォルダーに.sceAファイルがありません。",
        "level without a Minf chunk" => "レベルにMinfチャンクがありません。",
        "line that is not like key = \"value\"" => {
            "「キー = \"値\"」の形になっていない行があります。"
        }
        "line without a number in a list" => "番号で始まっていない行があります。",
        "list that is not like cinemascope = [200, 201]" => {
            "cinemascopeは「cinemascope = [200, 201]」の形で書いてください。"
        }
        "not a valid BMP file" => "BMPファイルとして読み込めません。",
        "not a valid JPEG file" => "JPEGファイルとして読み込めません。",
        "not a valid PNG file" => "PNGファイルとして読み込めません。",
        "not a valid WAV file" => "WAVファイルとして読み込めません。",
        "number that occurs twice in a list" => "同じ番号の行が2つあります。",
        "several files of the same type" => "同じ種類のファイルが複数あります。",
        "two files for this resource" => "このリソースのファイルが2つあります。",
        "two levels with this number" => "同じ番号のレベルが2つあります。",
        "two scripts with the same name" => "同じ名前のスクリプトが2つあります。",
        "type or creator without 4 characters" => {
            "typeとcreatorは、それぞれ4文字で指定してください。"
        }
        "unknown key" => "不明なキーがあります。",
        "unknown value" => "使えない値が指定されています。",

        // Mistakes in a terminal text file
        "#ENDTERMINAL is missing before this #TERMINAL" => {
            "この#TERMINALの前に#ENDTERMINALがありません。"
        }
        "#ENDTERMINAL is missing for this #TERMINAL" => {
            "この#TERMINALに対応する#ENDTERMINALがありません。"
        }
        "#TERMINAL needs a number" => "#TERMINALの後に番号が必要です。",
        "#TERMINAL numbers must count up from 0" => "#TERMINALの番号は0からの連番にしてください。",
        "a centered #PICT cannot have text" => "CENTERを指定した#PICTにはテキストを書けません。",
        "expected #TERMINAL" => "#TERMINALより前にテキストや指示があります。",
        "only RIGHT or CENTER can follow the number" => {
            "番号の後に書けるのは、RIGHTかCENTERだけです。"
        }
        "text must follow a group, such as #INFORMATION" => {
            "テキストの前に、#INFORMATIONなどのグループが必要です。"
        }
        "the argument must be a number from -32768 to 32767" => {
            "-32768から32767までの番号を指定してください。"
        }
        "the line has a NUL character" => "この行にNUL文字が含まれています。",
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::encoding::TextEncoding;

    /// Texts with a space that are not part of a message.
    const NOT_MESSAGES: [&str; 10] = [
        "Level Select Names.txt",
        "Mac OS Roman",
        "Resource Names.txt",
        "Unnamed Level",
        "Jjaro goo",
        "INTERLEVEL TELEPORT",
        "INTRALEVEL TELEPORT",
        // Texts of `Warning`, which have their own translation.
        "not a map for Marathon 2 or later",
        "too large for a resource fork, so stored in the WAD",
        "no translation",
    ];

    /// Finds the texts in the source files that a message may show.
    fn texts(folder: &Path, found: &mut Vec<String>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if path.is_dir() {
                if name != "bin" {
                    texts(&path, found);
                }
                continue;
            }
            if ["tests.rs", "error.rs", "lint.rs", "message.rs"].contains(&name) {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            let source = source.split("#[cfg(test)]\nmod").next().unwrap();
            for line in source.lines().map(str::trim) {
                if line.starts_with("//") {
                    continue;
                }
                let line = line.replace("\\\"", "\u{1}");
                let parts: Vec<_> = line.split('"').collect();
                for pair in parts.windows(2).step_by(2) {
                    let [before, text] = [pair[0], pair[1]];
                    // Single words are mostly names, unless an error has them.
                    let in_error = ["OutOfBounds(", "Invalid(", "TooLarge(", "Unsupported("]
                        .iter()
                        .any(|variant| before.ends_with(variant));
                    let plain = |c: char| c.is_ascii_graphic() || c == ' ' || c == '\u{1}';
                    if (in_error || text.trim().contains(' '))
                        && text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '#')
                        && !text.contains(['{', '\\'])
                        && text.chars().all(plain)
                    {
                        found.push(text.replace('\u{1}', "\""));
                    }
                }
            }
        }
    }

    #[test]
    fn every_text_is_translated() {
        let mut found = Vec::new();
        texts(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        assert!(found.len() > 90, "{}", found.len());
        found.retain(|text| {
            let text: &'static str = text.clone().leak();
            japanese(text) == text && !NOT_MESSAGES.contains(&text)
        });
        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn errors_name_the_file_and_the_place() {
        let error = Error::File {
            path: "19 a/a.term.txt".to_owned(),
            source: Box::new(Error::Unencodable {
                encoding: TextEncoding::ShiftJis,
                character: '😀',
                line: 12,
                column: 3,
            }),
        };
        assert_eq!(
            error.message(Language::Japanese),
            "19 a/a.term.txt：12行目の3文字目：「😀」はShift_JISにない文字です。"
        );
        assert_eq!(error.message(Language::English), error.to_string());
    }

    #[test]
    fn warnings_give_the_reason() {
        let warning = Warning {
            path: "Resources/PICT/1.pct".to_owned(),
            kind: WarningKind::NotConverted(Error::Unsupported("pictures with a mask")),
        };
        assert_eq!(
            warning.message(Language::Japanese),
            "Resources/PICT/1.pct：変換できないため、元の形式のまま書き出しました。\
             理由：マスクのある画像にはまだ対応していません。"
        );
        assert_eq!(warning.message(Language::English), warning.to_string());
    }
}

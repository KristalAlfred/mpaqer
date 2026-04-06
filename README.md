# mpaqer

MPQ archive library and CLI for World of Warcraft 3.3.5 (WOTLK). Read, create, and verify MPQ archives.

## Installation

**CLI:**

```sh
cargo install mpq-cli
```

**Library:**

```sh
cargo add mpq
```

## CLI usage

```sh
mpq info <archive>              # show header details
mpq list <archive>              # list files
mpq list -l <archive>           # list with sizes and flags
mpq extract <archive> -o <dir>  # extract all files
mpq extract <archive> File.dbc  # extract specific file
mpq verify <archive>            # verify CRC/MD5 integrity
mpq create <out> --from <dir>   # create archive from directory
```

### Creating archives

```sh
mpq create patch.mpq --from my-mod/

# options
mpq create patch.mpq --from my-mod/ --sector-shift 4    # 8192-byte sectors
mpq create patch.mpq --from my-mod/ --compression-level 9
mpq create patch.mpq --from my-mod/ --no-compress        # store raw
mpq create patch.mpq --from my-mod/ --no-attributes      # skip (attributes) file
```

Directory structure is preserved with backslash separators. A `(listfile)` and `(attributes)` are generated automatically.

### External listfiles

If an archive has no internal listfile, provide one:

```sh
mpq list --listfile names.txt <archive>
mpq extract --listfile names.txt <archive>
```

## Library usage

```rust
use mpq::Archive;

let mut archive = Archive::open("patch.mpq")?;

for name in archive.file_names() {
    println!("{name}");
}

let data = archive.read_file("DBFilesClient\\Item.dbc")?;
```

### Creating archives

```rust
use mpq::ArchiveWriter;

let mut writer = ArchiveWriter::new();
writer.add_file("Units\\Human.txt", data);
writer.add_file("Scripts\\init.lua", other_data);
writer.write_to_path("my-mod.mpq")?;
```

For fine-grained control:

```rust
use mpq::writer::{ArchiveWriter, CreateOptions};

let opts = CreateOptions {
    sector_size_shift: 4,                        // 8192-byte sectors
    compression: flate2::Compression::best(),
    write_attributes: false,
    ..CreateOptions::default()
};

let mut writer = ArchiveWriter::with_options(opts);
writer.add_file("readme.txt", b"hello".to_vec());
writer.write_to_path("out.mpq")?;
```

## Tests

```sh
cargo test --workspace
```

## License

MIT — see [LICENSE](LICENSE).

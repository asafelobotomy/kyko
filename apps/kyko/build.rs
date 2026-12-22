//! Builds the C++ grid item: runs moc over its header (cxx-qt-build only runs moc for its own
//! QObjects) and bakes the glyph shaders with Qt's shader tool.
use std::path::{Path, PathBuf};
use std::process::Command;

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

/// `qmake -query NAME`, with the qmake cxx-qt-build itself uses ($QMAKE, else qmake6).
fn qmake_query(name: &str) -> Option<PathBuf> {
    let qmake = std::env::var("QMAKE").unwrap_or_else(|_| "qmake6".into());
    let out = Command::new(qmake).args(["-query", name]).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| PathBuf::from(s))
}

fn tool(name: &str, dirs: &[Option<PathBuf>]) -> PathBuf {
    dirs.iter()
        .flatten()
        .map(|d| d.join(name))
        .find(|p| p.exists())
        .unwrap_or_else(|| panic!("Qt 6 tool {name} not found (qt6-base, qt6-shadertools)"))
}

/// The grid item's C++: one header for QML and moc, one shared by its translation units.
const CPP_HEADERS: &[&str] = &["cpp/gridview.h", "cpp/gridview_p.h", "cpp/uqwheel.h"];
const CPP_SOURCES: &[&str] = &[
    "cpp/gridview.cpp",
    "cpp/controller.cpp",
    "cpp/gridatlas.cpp",
    "cpp/gridnodes.cpp",
    "cpp/gridpaint.cpp",
    "cpp/gridinput.cpp",
    "cpp/boxdraw.cpp",
    "cpp/uqwheel_quick.cpp",
];

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let libexecs = qmake_query("QT_HOST_LIBEXECS");
    let bins = qmake_query("QT_HOST_BINS");
    let moc = tool(
        "moc",
        &[libexecs.clone(), bins.clone(), Some("/usr/lib/qt6".into())],
    );
    let qsb = tool("qsb", &[bins, libexecs, Some("/usr/lib/qt6/bin".into())]);

    let header = std::fs::canonicalize("cpp/gridview.h").unwrap();
    let moc_out = out.join("moc_gridview.cpp");
    let ok = Command::new(moc)
        .arg(&header)
        .arg("-o")
        .arg(&moc_out)
        .status()
        .unwrap()
        .success();
    assert!(ok, "moc failed");

    for name in ["glyph.vert", "glyph.frag"] {
        let ok = Command::new(&qsb)
            .args(["--qt6", "-b", "-o"])
            .arg(out.join(format!("{name}.qsb")))
            .arg(Path::new("shaders").join(name))
            .status()
            .unwrap()
            .success();
        assert!(ok, "qsb failed for {name}");
        println!("cargo::rerun-if-changed=shaders/{name}");
    }
    for f in CPP_HEADERS.iter().chain(CPP_SOURCES) {
        println!("cargo::rerun-if-changed={f}");
    }
    // The shaders go into the binary as a Qt resource: a path into the build tree would not
    // survive packaging.
    let qrc = out.join("shaders.qrc");
    std::fs::write(
        &qrc,
        format!(
            "<RCC><qresource prefix=\"/kyko/shaders\"><file alias=\"glyph.vert.qsb\">{v}</file><file alias=\"glyph.frag.qsb\">{f}</file></qresource></RCC>",
            v = out.join("glyph.vert.qsb").display(),
            f = out.join("glyph.frag.qsb").display()
        ),
    )
    .unwrap();
    let builder = CxxQtBuilder::new_qml_module(QmlModule::new("org.kyko.app").qml_files([
        QmlFile::from("qml/Main.qml"),
        QmlFile::from("qml/DropDown.qml"),
        QmlFile::from("qml/Workspace.qml"),
        QmlFile::from("qml/TabStrip.qml"),
        QmlFile::from("qml/FindBar.qml"),
        QmlFile::from("qml/UnicodePicker.qml"),
        QmlFile::from("qml/CommandPalette.qml"),
        QmlFile::from("qml/CompleteMenu.qml"),
        QmlFile::from("qml/ConfirmBox.qml"),
        QmlFile::from("qml/Preferences.qml"),
        QmlFile::from("qml/PluginsPage.qml"),
        QmlFile::from("qml/PluginCard.qml"),
        QmlFile::from("qml/CatalogRow.qml"),
        QmlFile::from("qml/Chip.qml"),
        QmlFile::from("qml/EditIcon.qml"),
        QmlFile::from("qml/EditBar.qml"),
        QmlFile::from("qml/EditMenu.qml"),
        QmlFile::from("qml/ExportBox.qml"),
        QmlFile::from("qml/Theme.qml").singleton(true),
        QmlFile::from("qml/UqThemeBase.qml"),
        QmlFile::from("qml/UqPick.qml"),
        QmlFile::from("qml/UqScrollBar.qml"),
        QmlFile::from("qml/UqChangedMark.qml"),
        QmlFile::from("qml/UqCopy.qml"),
        // uQ's uq-nav kit: every click has a keyboard path.
        QmlFile::from("qml/UqFocusRing.qml"),
        QmlFile::from("qml/UqTapArea.qml"),
    ]))
    .qt_module("Gui")
    .qt_module("Quick")
    .files(["src/bridge.rs"])
    .cpp_file(moc_out)
    .qrc(&qrc);
    let builder = CPP_SOURCES.iter().fold(builder, |b, f| b.cpp_file(f));
    // SAFETY: only adds a warning flag for the C++ files.
    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.flag_if_supported("-Wno-sfinae-incomplete");
        })
    };
    builder.build();
}

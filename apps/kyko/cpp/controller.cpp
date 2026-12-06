// The Controller QML talks to, and the calls Rust makes into the window.
#include "gridview_p.h"

#include <QtGui/QRegion>
#include <QtGui/QWindow>

#include <QtCore/QPointer>
#include <QtCore/QProcess>
#include <QtCore/QTimer>
#include <mutex>
#include <vector>
#include <QtGui/QFontMetricsF>
#include <QtGui/QGuiApplication>
#include <QtGui/QClipboard>
#include <QtGui/QInputMethodEvent>
#include <QtGui/QKeyEvent>
#include <QtGui/QGlyphRun>
#include <QtGui/QPainter>
#include <QtGui/QPainterPath>
#include <QtGui/QTextLayout>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGGeometryNode>
#include <QtQuick/QSGMaterial>
#include <QtQuick/QSGMaterialShader>
#include <QtQuick/QSGSimpleTextureNode>
#include <QtQuick/QSGTexture>
#include <QtQuick/QSGVertexColorMaterial>
#include <algorithm>
#include <cmath>
#include <cstring>

#include "kyko/src/bridge.cxx.h"

QList<QPointer<GridView>> g_views;
QPointer<Controller> g_ctl;

void grid_request_repaint() {
    for (const QPointer<GridView>& p : std::as_const(g_views))
        if (GridView* v = p)
            QMetaObject::invokeMethod(v, [v] { v->update(); v->refreshHeader(); }, Qt::QueuedConnection);
}

void controller_copy(rust::Str text, bool primary) {
    const QString s = QString::fromUtf8(text.data(), int(text.size()));
    QMetaObject::invokeMethod(
        qApp,
        [s, primary] {
            QClipboard* c = QGuiApplication::clipboard();
            if (!primary)
                c->setText(s, QClipboard::Clipboard);
            else if (c->supportsSelection())
                c->setText(s, QClipboard::Selection);
        },
        Qt::QueuedConnection);
}

void grid_bell(quint32 pane, int mode) {
    for (const QPointer<GridView>& p : std::as_const(g_views))
        if (GridView* v = p)
            QMetaObject::invokeMethod(
                v, [v, pane, mode] {
                    if (quint32(v->pane()) == pane)
                        v->bell(mode);
                },
                Qt::QueuedConnection);
}

void controller_paste(quint32 pane) {
    QMetaObject::invokeMethod(
        qApp,
        [pane] {
            const std::string s = QGuiApplication::clipboard()->text().toStdString();
            if (!s.empty())
                kyko_paste(pane, rust::Str(s.data(), s.size()));
        },
        Qt::QueuedConnection);
}

void controller_toast(rust::Str text) {
    const QString s = QString::fromUtf8(text.data(), int(text.size()));
    if (Controller* c = g_ctl)
        QMetaObject::invokeMethod(c, [c, s] { Q_EMIT c->toast(s); }, Qt::QueuedConnection);
}

void Controller::edit(const QString& op) const {
    const std::string o = op.toStdString();
    kyko_edit(rust::Str(o.data(), o.size()));
}

bool Controller::hasSelection() const { return kyko_has_selection(); }

QString Controller::exportPath() const { return QString::fromStdString(std::string(kyko_export_path())); }

QString Controller::exportTo(const QString& path) const {
    const std::string p = path.toStdString();
    return QString::fromStdString(std::string(kyko_export_to(rust::Str(p.data(), p.size()))));
}

void controller_layout_changed() {
    if (Controller* c = g_ctl)
        QMetaObject::invokeMethod(c, [c] { Q_EMIT c->layoutChanged(); }, Qt::QueuedConnection);
}

// Commands that came before the window existed: the D-Bus activation that starts the drop-down
// delivers its Toggle (the first F12 after login) while QML is still loading. Kept, in order, and
// sent once the Controller is made, so that first press shows the drop-down instead of vanishing.
static std::mutex g_early_lock;
static std::vector<int> g_early;

void controller_send(int code) {
    std::lock_guard<std::mutex> guard(g_early_lock);
    if (Controller* c = g_ctl)
        QMetaObject::invokeMethod(c, [c, code] { Q_EMIT c->command(code); }, Qt::QueuedConnection);
    else
        g_early.push_back(code);
}

void grid_reload_look() {
    for (const QPointer<GridView>& p : std::as_const(g_views))
        if (GridView* v = p)
            QMetaObject::invokeMethod(v, [v] { v->reloadLook(); }, Qt::QueuedConnection);
    if (Controller* c = g_ctl)
        QMetaObject::invokeMethod(c, [c] { Q_EMIT c->lookChanged(); }, Qt::QueuedConnection);
}

void grid_register() {
    qmlRegisterType<GridView>("org.kyko.app", 1, 0, "GridView");
    qmlRegisterType<Controller>("org.kyko.app", 1, 0, "Controller");
}

Controller::Controller(QObject* parent) : QObject(parent) {
    {
        std::lock_guard<std::mutex> guard(g_early_lock);
        g_ctl = this;
        for (int code : g_early)
            QMetaObject::invokeMethod(this, [this, code] { Q_EMIT command(code); }, Qt::QueuedConnection);
        g_early.clear();
    }
    // The last shell can end before the window exists: the quit it asked for is still owed.
    if (kyko_exit_status() >= 0)
        QMetaObject::invokeMethod(this, [this] { Q_EMIT command(3); }, Qt::QueuedConnection);
}

Controller::~Controller() {
    if (g_ctl == this)
        g_ctl = nullptr;
}

int Controller::setting(const QString& name) const {
    const std::string n = name.toStdString();
    return kyko_setting(rust::Str(n.data(), n.size()));
}

void Controller::setVisible(bool visible) const { kyko_set_visible(visible); }

bool Controller::promptOpen() const { return kyko_prompt_open(); }

void Controller::setInputRegion(QObject* window, int x, int y, int w, int h) const {
    // On Wayland a window's mask is its surface's input region.
    if (auto* win = qobject_cast<QWindow*>(window))
        win->setMask(w > 0 && h > 0 ? QRegion(x, y, w, h) : QRegion());
}

QString Controller::layout() const { return str(kyko_layout()); }
void Controller::confirm(bool yes) const { kyko_confirm(yes); }
QString Controller::unicodeSearch(const QString& query) const {
    const QByteArray q = query.toUtf8();
    return str(kyko_unicode_search(rust::Str(q.data(), q.size())));
}
void Controller::unicodeDone(const QString& text, bool typed) const {
    const QByteArray t = text.toUtf8();
    kyko_unicode_done(rust::Str(t.data(), t.size()), typed);
}
QString Controller::paletteItems(const QString& query) const {
    const QByteArray q = query.toUtf8();
    return str(kyko_palette_items(rust::Str(q.data(), q.size())));
}
void Controller::paletteDone(const QString& id) const {
    const QByteArray t = id.toUtf8();
    kyko_palette_done(rust::Str(t.data(), t.size()));
}
QString Controller::completeItems() const { return str(kyko_complete_items()); }
void Controller::completeDone(int index) const { kyko_complete_done(index); }
void GridView::refreshHeader() {
    const QString h = str(kyko_sticky_header(quint32(m_pane)));
    if (h != m_header) {
        m_header = h;
        Q_EMIT stickyHeaderChanged();
    }
}
void Controller::search(int op, const QString& text) const {
    const std::string t = text.toStdString();
    kyko_search(quint8(op), rust::Str(t.data(), t.size()));
}
QString Controller::prefsPages() const { return str(kyko_prefs_pages()); }
QString Controller::prefsValues() const { return str(kyko_prefs_values()); }
QString Controller::promptPreview() const { return str(kyko_prompt_preview()); }
QString Controller::importTheme(const QString& path) const {
    const QByteArray p = path.toUtf8();
    return str(kyko_import_theme(rust::Str(p.data(), p.size())));
}
QString Controller::prefsSet(const QString& key, const QString& json) const {
    const std::string k = key.toStdString(), j = json.toStdString();
    return str(kyko_prefs_set(rust::Str(k.data(), k.size()), rust::Str(j.data(), j.size())));
}
QString Controller::prefsReset(const QString& page) const {
    const std::string p = page.toStdString();
    return str(kyko_prefs_reset(rust::Str(p.data(), p.size())));
}
QString Controller::prefsKey(int key, int mods, const QString& text) const {
    const std::string t = text.toStdString();
    return str(kyko_prefs_key(quint32(key), quint32(mods), rust::Str(t.data(), t.size())));
}
QString Controller::prefsPage() const { return str(kyko_prefs_page()); }
QString Controller::pluginsState() const { return str(kyko_plugins_state()); }
QString Controller::pluginsStart(const QString& argsJson) const {
    const std::string a = argsJson.toStdString();
    return str(kyko_plugins_start(rust::Str(a.data(), a.size())));
}
QString Controller::pluginsPoll() const { return str(kyko_plugins_poll()); }
QString Controller::shot() const { return str(kyko_test_shot()); }
int Controller::shotDelay() const {
    const int ms = qEnvironmentVariableIntValue("KYKO_TEST_MS");
    return ms > 0 ? ms : 1500;
}
QString Controller::fixedTitle() const { return str(kyko_fixed_title()); }
QString Controller::backgroundImage() const { return str(kyko_background_image()); }
void Controller::action(const QString& name) const {
    const std::string n = name.toStdString();
    kyko_action(rust::Str(n.data(), n.size()));
}
void Controller::focusPane(int pane) const { kyko_focus_pane(quint32(pane)); }
void Controller::focusTab(int tab) const { kyko_focus_tab(quint32(tab)); }
void Controller::closeTab(int tab) const { kyko_close_tab(quint32(tab)); }
void Controller::closePane(int pane) const { kyko_close_pane(quint32(pane)); }
void Controller::dismiss(int pane) const { kyko_dismiss(quint32(pane)); }
void Controller::setRatio(int tab, const QString& path, double ratio) const {
    const std::string p = path.toStdString();
    kyko_set_ratio(quint32(tab), rust::Str(p.data(), p.size()), ratio);
}
void Controller::renameTab(int tab, const QString& name) const {
    const std::string n = name.toStdString();
    kyko_rename_tab(quint32(tab), rust::Str(n.data(), n.size()));
}

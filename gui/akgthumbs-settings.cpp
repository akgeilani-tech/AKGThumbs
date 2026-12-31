// Diálogo de configuración de AKGThumbs.
//
// Se compila aparte del binario Rust y se instala como AKGThumbs-settings.
// El thumbnailer sigue siendo Rust puro; Qt solo se usa para esta ventana.

#include <QApplication>
#include <QCheckBox>
#include <QDialog>
#include <QDialogButtonBox>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGroupBox>
#include <QHash>
#include <QHBoxLayout>
#include <QIcon>
#include <QLabel>
#include <QMessageBox>
#include <QPushButton>
#include <QSaveFile>
#include <QStandardPaths>
#include <QString>
#include <QTextBrowser>
#include <QTextStream>
#include <QToolButton>
#include <QUrl>
#include <QVBoxLayout>

#ifndef AKGTHUMBS_VERSION
#define AKGTHUMBS_VERSION "desconocida"
#endif

namespace {

struct Format {
    const char *id;
    const char *label;
};

const Format kFormats[] = {
    {"cbr", "CBR Image Archives"},
    {"cbz", "CBZ Image Archives"},
    {"cb7", "CB7 Image Archives"},
    {"epub", "EPUB ebooks"},
    {"rar", "RAR Archives"},
    {"zip", "ZIP Archives"},
    {"7z", "7z Archives"},
};

QString formatId(const Format &format)
{
    return QString::fromLatin1(format.id);
}

QString configPath()
{
    QString base = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    if (base.isEmpty()) {
        base = QDir::homePath() + QStringLiteral("/.config");
    }
    return base + QStringLiteral("/akgthumbs/config");
}

QHash<QString, bool> readSettings()
{
    QHash<QString, bool> values;
    for (const Format &format : kFormats) {
        values.insert(formatId(format), true);
    }
    values.insert(QStringLiteral("large_enabled"), true);
    values.insert(QStringLiteral("large_confirm"), true);
    values.insert(QStringLiteral("folder_context_menu_enabled"), true);
    values.insert(QStringLiteral("folder_context_menu_confirm"), true);
    values.insert(QStringLiteral("folder_context_menu_subfolders"), false);

    QFile file(configPath());
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return values;
    }

    QTextStream in(&file);
    while (!in.atEnd()) {
        const QString line = in.readLine().trimmed();
        if (line.isEmpty() || line.startsWith(QLatin1Char('#'))) {
            continue;
        }
        const int separator = line.indexOf(QLatin1Char('='));
        if (separator < 0) {
            continue;
        }
        const QString key = line.left(separator).trimmed();
        const QString value = line.mid(separator + 1).trimmed().toLower();

        bool known = key == QLatin1String("large_enabled")
            || key == QLatin1String("large_confirm")
            || key == QLatin1String("folder_context_menu_enabled")
            || key == QLatin1String("folder_context_menu_confirm")
            || key == QLatin1String("folder_context_menu_subfolders");
        if (!known) {
            for (const Format &format : kFormats) {
                if (key == formatId(format)) {
                    known = true;
                    break;
                }
            }
        }
        if (!known) {
            continue;
        }

        bool parsed;
        if (value == QLatin1String("true") || value == QLatin1String("1")
            || value == QLatin1String("yes") || value == QLatin1String("on")) {
            parsed = true;
        } else if (value == QLatin1String("false") || value == QLatin1String("0")
                   || value == QLatin1String("no") || value == QLatin1String("off")) {
            parsed = false;
        } else {
            continue;
        }

        values[key] = parsed;
    }
    return values;
}

bool writeSettings(const QHash<QString, bool> &values)
{
    const QString path = configPath();
    if (!QDir().mkpath(QFileInfo(path).absolutePath())) {
        return false;
    }

    QSaveFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Text)) {
        return false;
    }

    QTextStream out(&file);
    out << "# AKGThumbs: tipos de archivo con miniatura habilitada.\n";
    out << "# Editable desde AKGThumbs --settings.\n";
    for (const Format &format : kFormats) {
        const QString id = formatId(format);
        out << format.id << '=' << (values.value(id, true) ? "true" : "false") << '\n';
    }
    out << "\n# Habilitar miniaturas de archivos muy grandes (lentas o con errores rápidos).\n";
    out << "large_enabled="
        << (values.value(QStringLiteral("large_enabled"), true) ? "true" : "false") << '\n';
    out << "# Mostrar diálogo de confirmación antes de generarlas en segundo plano.\n";
    out << "large_confirm="
        << (values.value(QStringLiteral("large_confirm"), true) ? "true" : "false") << '\n';
    out << "\n# Habilitar cambio de icono de carpeta en el menú contextual de Dolphin.\n";
    out << "folder_context_menu_enabled="
        << (values.value(QStringLiteral("folder_context_menu_enabled"), true) ? "true" : "false") << '\n';
    out << "# Mostrar diálogo de confirmación antes de aplicar el icono desde el menú.\n";
    out << "folder_context_menu_confirm="
        << (values.value(QStringLiteral("folder_context_menu_confirm"), true) ? "true" : "false") << '\n';
    out << "# Aplicar el icono también a las subcarpetas de la carpeta seleccionada.\n";
    out << "folder_context_menu_subfolders="
        << (values.value(QStringLiteral("folder_context_menu_subfolders"), false) ? "true" : "false") << '\n';
    return file.commit();
}

QIcon applicationIcon()
{
    QIcon icon = QIcon::fromTheme(QStringLiteral("akgthumbs"));
    if (!icon.isNull()) {
        return icon;
    }

    const QString nextToBinary = QCoreApplication::applicationDirPath()
        + QStringLiteral("/../share/icons/hicolor/512x512/apps/akgthumbs.png");
    return QIcon(nextToBinary);
}

QString thirdPartyDocument()
{
    const QString candidate = QCoreApplication::applicationDirPath()
        + QStringLiteral("/../share/doc/akgthumbs/THIRD-PARTY.md");
    const QFileInfo info(candidate);
    return info.exists() ? info.canonicalFilePath() : QString();
}

QString aboutHtml()
{
    QString html = QStringLiteral(
        "<h3>Proyecto</h3>"
        "<p><b>AKGThumbs</b> — MIT OR Apache-2.0.<br>"
        "© 2026 akgeilani-tech.<br>"
        "<a href=\"https://github.com/akgeilani-tech/AKGThumbs\">"
        "github.com/akgeilani-tech/AKGThumbs</a></p>"

        "<h3>Créditos y licencias</h3>"
        "<ul>"
        "<li><b>Inspiración:</b> DarkThumbs (fire-eggs). No se usa su código; "
        "su repositorio no declara licencia.</li>"
        "<li><b>UnRAR:</b> RARLAB. Licencia UnRAR; solo se usa para extraer. "
        "<a href=\"https://www.rarlab.com/license.htm\">Licencia UnRAR</a>.</li>"
        "<li><b>Qt 6:</b> The Qt Company. LGPL-3.0, enlace dinámico.</li>"
        "<li><b>KDialog:</b> KDE. GPL-2.0-or-later; interfaz alternativa.</li>"
        "</ul>"

        "<h3>Dependencias Rust</h3>"
        "<ul>"
        "<li><b>zip</b> — MIT</li>"
        "<li><b>sevenz-rust2</b> — Apache-2.0</li>"
        "<li><b>unrar</b> — MIT OR Apache-2.0 (envoltorio; UnRAR aparte)</li>"
        "<li><b>image</b> — MIT OR Apache-2.0</li>"
        "<li><b>md-5</b> — MIT OR Apache-2.0</li>"
        "<li><b>png</b> — MIT OR Apache-2.0</li>"
        "<li><b>Rust</b> — MIT OR Apache-2.0</li>"
        "</ul>"
        "<p>Las dependencias transitivas conservan sus licencias en sus paquetes.</p>");

    const QString thirdParty = thirdPartyDocument();
    if (!thirdParty.isEmpty()) {
        html += QStringLiteral("<p><a href=\"%1\">Licencias completas de terceros</a></p>")
                    .arg(QUrl::fromLocalFile(thirdParty).toString().toHtmlEscaped());
    }
    return html;
}

void showAbout(QWidget *parent, const QIcon &icon)
{
    QDialog about(parent);
    about.setWindowTitle(QStringLiteral("Acerca de AKGThumbs"));
    about.setWindowIcon(icon);
    about.setWindowFlag(Qt::WindowMaximizeButtonHint, false);

    auto *layout = new QVBoxLayout(&about);

    auto *header = new QHBoxLayout;
    auto *logo = new QLabel;
    logo->setPixmap(icon.pixmap(72, 72));
    logo->setAlignment(Qt::AlignTop);
    header->addWidget(logo);

    auto *title = new QLabel(
        QStringLiteral("<h2 style=\"margin:0\">AKGThumbs %1</h2>"
                       "<p style=\"margin:0\">Generador rápido de miniaturas para archivos<br>"
                       "comprimidos en KDE Plasma y Dolphin.</p>")
            .arg(QStringLiteral(AKGTHUMBS_VERSION)));
    title->setTextFormat(Qt::RichText);
    header->addWidget(title, 1);
    layout->addLayout(header);

    auto *text = new QTextBrowser;
    text->setOpenExternalLinks(true);
    text->setHtml(aboutHtml());
    layout->addWidget(text, 1);

    auto *buttons = new QDialogButtonBox(QDialogButtonBox::Close);
    if (auto *close = buttons->button(QDialogButtonBox::Close)) {
        close->setText(QStringLiteral("Cerrar"));
    }
    QObject::connect(buttons, &QDialogButtonBox::rejected, &about, &QDialog::reject);
    layout->addWidget(buttons);

    about.setFixedSize(560, 460);
    about.exec();
}

} // namespace

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    QApplication::setApplicationName(QStringLiteral("AKGThumbs"));
    QApplication::setApplicationVersion(QStringLiteral(AKGTHUMBS_VERSION));
    QApplication::setDesktopFileName(QStringLiteral("akgthumbs-settings"));
    QApplication::setWindowIcon(applicationIcon());

    if (app.arguments().contains(QStringLiteral("--about"))) {
        showAbout(nullptr, applicationIcon());
        return 0;
    }
    if (app.arguments().contains(QStringLiteral("--version"))) {
        QTextStream(stdout) << "AKGThumbs " << AKGTHUMBS_VERSION << '\n';
        return 0;
    }
    if (app.arguments().contains(QStringLiteral("--print"))) {
        const QHash<QString, bool> values = readSettings();
        QTextStream out(stdout);
        for (const Format &format : kFormats) {
            out << format.id << '='
                << (values.value(formatId(format), true) ? "true" : "false") << '\n';
        }
        out << "large_enabled="
            << (values.value(QStringLiteral("large_enabled"), true) ? "true" : "false") << '\n';
        out << "large_confirm="
            << (values.value(QStringLiteral("large_confirm"), true) ? "true" : "false") << '\n';
        out << "folder_context_menu_enabled="
            << (values.value(QStringLiteral("folder_context_menu_enabled"), true) ? "true" : "false") << '\n';
        out << "folder_context_menu_confirm="
            << (values.value(QStringLiteral("folder_context_menu_confirm"), true) ? "true" : "false") << '\n';
        out << "folder_context_menu_subfolders="
            << (values.value(QStringLiteral("folder_context_menu_subfolders"), false) ? "true" : "false") << '\n';
        return 0;
    }

    const QHash<QString, bool> current = readSettings();

    QDialog dialog;
    dialog.setWindowTitle(QStringLiteral("AKGThumbs"));
    dialog.setWindowIcon(applicationIcon());
    dialog.setWindowFlag(Qt::WindowMaximizeButtonHint, false);

    auto *layout = new QVBoxLayout(&dialog);
    auto *group = new QGroupBox(QStringLiteral("Tipos de archivo"), &dialog);
    auto *groupLayout = new QVBoxLayout(group);

    QHash<QString, QCheckBox *> boxes;
    for (const Format &format : kFormats) {
        const QString id = formatId(format);
        auto *box = new QCheckBox(QString::fromUtf8(format.label), group);
        box->setChecked(current.value(id, true));
        groupLayout->addWidget(box);
        boxes.insert(id, box);
    }

    layout->addWidget(group);

    auto *largeGroup = new QGroupBox(QStringLiteral("Opciones especiales"), &dialog);
    auto *largeLayout = new QVBoxLayout(largeGroup);
    auto *largeEnabled = new QCheckBox(
        QStringLiteral("Habilitar la generación de miniaturas en archivos muy grandes"),
        largeGroup);
    largeEnabled->setChecked(current.value(QStringLiteral("large_enabled"), true));
    largeLayout->addWidget(largeEnabled);
    auto *largeConfirm = new QCheckBox(
        QStringLiteral("Mostrar diálogo de confirmación"),
        largeGroup);
    largeConfirm->setChecked(current.value(QStringLiteral("large_confirm"), true));
    largeConfirm->setEnabled(largeEnabled->isChecked());
    auto *largeConfirmRow = new QHBoxLayout;
    largeConfirmRow->setContentsMargins(24, 0, 0, 0);
    largeConfirmRow->addWidget(largeConfirm);
    largeLayout->addLayout(largeConfirmRow);
    QObject::connect(largeEnabled, &QCheckBox::toggled,
                     largeConfirm, &QWidget::setEnabled);

    auto *folderRow = new QHBoxLayout;
    auto *folderIcons = new QCheckBox(
        QStringLiteral("Habilitar cambio de icono de carpeta en el menú contextual"),
        largeGroup);
    folderIcons->setChecked(current.value(QStringLiteral("folder_context_menu_enabled"), true));
    folderRow->addWidget(folderIcons);
    folderRow->addStretch();
    auto *folderHelp = new QToolButton(largeGroup);
    folderHelp->setText(QStringLiteral("?"));
    folderHelp->setToolTip(QStringLiteral("¿Cómo usar el icono de carpeta en el menú contextual?"));
    folderHelp->setAccessibleName(QStringLiteral("Ayuda sobre iconos de carpeta"));
    folderHelp->setAutoRaise(true);
    folderHelp->setFixedSize(22, 22);
    folderRow->addWidget(folderHelp);
    largeLayout->addLayout(folderRow);
    QObject::connect(folderHelp, &QToolButton::clicked, &dialog, [&dialog] {
        QMessageBox::information(
            &dialog,
            QStringLiteral("Iconos de carpeta"),
            QStringLiteral(
                "Para aplicar un icono propio a una carpeta, guarda dentro de ella un archivo "
                "oculto llamado .folder.svg, .folder.png o .folder.ico.\n\n"
                "Si hay varios, se usa .folder.svg, después .folder.png y finalmente .folder.ico.\n\n"
                "Después haz clic derecho sobre la carpeta en Dolphin y elige «Aplicar icono "
                ".folder». AKGThumbs creará o actualizará el archivo oculto .directory de la "
                "carpeta con Icon=./.folder.svg (o el formato elegido) y conservará el resto "
                "de ajustes.\n\n"
                "Pulsa F5 en Dolphin (o reinícialo) para ver el cambio."));
    });

    auto *folderConfirm = new QCheckBox(
        QStringLiteral("Mostrar diálogo de confirmación"),
        largeGroup);
    folderConfirm->setChecked(current.value(QStringLiteral("folder_context_menu_confirm"), true));
    folderConfirm->setEnabled(folderIcons->isChecked());
    auto *folderConfirmRow = new QHBoxLayout;
    folderConfirmRow->setContentsMargins(24, 0, 0, 0);
    folderConfirmRow->addWidget(folderConfirm);
    largeLayout->addLayout(folderConfirmRow);
    QObject::connect(folderIcons, &QCheckBox::toggled,
                     folderConfirm, &QWidget::setEnabled);

    auto *folderSubfolders = new QCheckBox(
        QStringLiteral("Aplicar a subcarpetas"),
        largeGroup);
    folderSubfolders->setChecked(
        current.value(QStringLiteral("folder_context_menu_subfolders"), false));
    folderSubfolders->setEnabled(folderIcons->isChecked());
    auto *folderSubfoldersRow = new QHBoxLayout;
    folderSubfoldersRow->setContentsMargins(24, 0, 0, 0);
    folderSubfoldersRow->addWidget(folderSubfolders);
    largeLayout->addLayout(folderSubfoldersRow);
    QObject::connect(folderIcons, &QCheckBox::toggled,
                     folderSubfolders, &QWidget::setEnabled);
    layout->addWidget(largeGroup);

    auto *bottom = new QHBoxLayout;
    auto *about = new QPushButton(QStringLiteral("Acerca de"), &dialog);
    about->setIcon(QIcon::fromTheme(QStringLiteral("help-about"),
                                    QIcon::fromTheme(QStringLiteral("dialog-information"))));
    about->setAutoDefault(false);
    bottom->addWidget(about);
    bottom->addStretch();

    auto *cancel = new QPushButton(QStringLiteral("Cancelar"), &dialog);
    auto *save = new QPushButton(QStringLiteral("Guardar"), &dialog);
    save->setDefault(true);
    bottom->addWidget(cancel);
    bottom->addWidget(save);
    layout->addLayout(bottom);

    // Ventana compacta de tamaño fijo: sin maximizar ni redimensionar.
    layout->setSizeConstraint(QLayout::SetFixedSize);

    QObject::connect(about, &QPushButton::clicked, [&dialog] {
        showAbout(&dialog, applicationIcon());
    });
    QObject::connect(cancel, &QPushButton::clicked, &dialog, &QDialog::reject);
    QObject::connect(save, &QPushButton::clicked, [&] {
        QHash<QString, bool> values;
        for (auto it = boxes.constBegin(); it != boxes.constEnd(); ++it) {
            values.insert(it.key(), it.value()->isChecked());
        }
        values.insert(QStringLiteral("large_enabled"), largeEnabled->isChecked());
        values.insert(QStringLiteral("large_confirm"), largeConfirm->isChecked());
        values.insert(QStringLiteral("folder_context_menu_enabled"), folderIcons->isChecked());
        values.insert(QStringLiteral("folder_context_menu_confirm"), folderConfirm->isChecked());
        values.insert(QStringLiteral("folder_context_menu_subfolders"), folderSubfolders->isChecked());
        if (!writeSettings(values)) {
            QMessageBox::critical(&dialog, QStringLiteral("AKGThumbs"),
                                  QStringLiteral("No se pudo guardar la configuración."));
            return;
        }
        dialog.accept();
    });

    dialog.exec();
    return 0;
}

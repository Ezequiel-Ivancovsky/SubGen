#include <QCoreApplication>
#include <QGuiApplication>
#include <QIcon>
#include <QPixmap>
#include <cstddef>
#include <cstdint>

extern "C" void subsgen_configure_app(const uint8_t* icon_data, size_t icon_len) {
    QCoreApplication::setOrganizationName(QStringLiteral("SubsGen"));
    QCoreApplication::setApplicationName(QStringLiteral("SubsGen"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("SubsGen"));
    QGuiApplication::setDesktopFileName(QStringLiteral("subsgen"));
    if (icon_data != nullptr && icon_len > 0) {
        QPixmap pm;
        if (pm.loadFromData(icon_data, static_cast<uint>(icon_len), "PNG")) {
            QGuiApplication::setWindowIcon(QIcon(pm));
        }
    }
}

#include <KDBusService>
#include <KWindowSystem>

#include <QApplication>
#include <QFileInfo>
#include <QIcon>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QString>
#include <QUrl>
#include <QWindow>

namespace
{
QString qmlFilePath()
{
    const QString configuredPath = qEnvironmentVariable("LHEADPHONE_QML_FILE");
    if (!configuredPath.isEmpty()) {
        return configuredPath;
    }
    return QStringLiteral("/usr/share/lheadphone/qml/Main.qml");
}

void activateRootWindow(QObject *root)
{
    if (!root) {
        return;
    }

    const bool invokedQmlShow = QMetaObject::invokeMethod(root, "showMainWindow", Qt::DirectConnection);

    auto *window = qobject_cast<QWindow *>(root);
    if (!window) {
        return;
    }

    if (!invokedQmlShow || !window->isVisible()) {
        window->show();
    }
    KWindowSystem::updateStartupId(window);
    window->raise();
    KWindowSystem::activateWindow(window);
}
}

int main(int argc, char *argv[])
{
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("lheadphone"));
    app.setApplicationDisplayName(QStringLiteral("LHeadphone"));
    app.setOrganizationDomain(QStringLiteral("lheadphone.local"));
    app.setDesktopFileName(QStringLiteral("lheadphone"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("lheadphone")));
    app.setQuitOnLastWindowClosed(false);

    KDBusService service(KDBusService::Unique);

    QQmlApplicationEngine engine;
    const QString qmlFile = qmlFilePath();
    engine.load(QUrl::fromLocalFile(qmlFile));
    if (engine.rootObjects().isEmpty()) {
        qCritical("lheadphone-ui: failed to load %s", qPrintable(QFileInfo(qmlFile).absoluteFilePath()));
        return 1;
    }

    QObject *root = engine.rootObjects().constFirst();
    QObject::connect(&service,
                     &KDBusService::activateRequested,
                     &app,
                     [root](const QStringList &, const QString &) {
                         activateRootWindow(root);
                     });

    return app.exec();
}

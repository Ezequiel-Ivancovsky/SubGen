#include <QGuiApplication>
#include <QMediaPlayer>
#include <QMediaMetaData>
#include <QAudioOutput>
#include <QAudioBufferOutput>
#include <QAudioBuffer>
#include <QAudioDevice>
#include <QMediaDevices>
#include <QVideoSink>
#include <QVideoFrame>
#include <QTimer>
#include <QUrl>
#include <iostream>

// Actual Qt decoding, not ffprobe: catches missing multimedia backends in packages.
int main(int argc, char **argv) {
    qputenv("QT_MEDIA_BACKEND", "ffmpeg");
    QGuiApplication app(argc, argv);
    if (argc != 2) return 2;
    QMediaPlayer player;
    QAudioOutput audio;
    const auto device = QMediaDevices::defaultAudioOutput();
    if (device.isNull()) { std::cerr << "No default audio device\n"; return 1; }
    audio.setDevice(device);
    audio.setVolume(0.5);
    std::cout << "Audio output: " << device.description().toStdString() << '\n';
    player.setAudioOutput(&audio);
    QAudioBufferOutput decodedAudio;
    player.setAudioBufferOutput(&decodedAudio);
    bool decodedSamples = false;
    QObject::connect(&decodedAudio, &QAudioBufferOutput::audioBufferReceived, &app,
        [&](const QAudioBuffer &buffer) { if (buffer.isValid() && buffer.frameCount() > 0) decodedSamples = true; });
    QVideoSink sink;
    player.setVideoSink(&sink);
    bool sought = false;
    QObject::connect(&player, &QMediaPlayer::errorOccurred, &app,
        [&](QMediaPlayer::Error, const QString &error) {
            std::cerr << error.toStdString() << '\n'; app.exit(1);
        });
    QObject::connect(&sink, &QVideoSink::videoFrameChanged, &app,
        [&](const QVideoFrame &frame) {
            if (!frame.isValid()) return;
            if (!sought) {
                sought = true;
                player.setPosition(qMin<qint64>(30000, player.duration() / 2));
            } else if (decodedSamples && frame.startTime() / 1000 >= qMin<qint64>(29000, player.duration() / 2 - 1000)) {
                if (player.audioTracks().isEmpty() || player.duration() <= 0) { app.exit(1); return; }
                std::cout << "PASS: decoded video and audio samples, unmuted output device, seek decoded; duration_ms="
                          << player.duration() << " frame=" << frame.width() << 'x' << frame.height() << '\n';
                app.exit(0);
            }
        });
    QTimer::singleShot(30000, &app, [&] { std::cerr << "Playback timeout\n"; app.exit(1); });
    player.setSource(QUrl::fromLocalFile(QString::fromLocal8Bit(argv[1])));
    player.play();
    return app.exec();
}

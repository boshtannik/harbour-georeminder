import QtQuick 2.6
import Sailfish.Silica 1.0
import com.jolla.settings.system 1.0
import QtPositioning 5.2
import QtMultimedia 5.0
import QtFeedback 5.0
import Nemo.Notifications 1.0
import Nemo.KeepAlive 1.2
import Nemo.Configuration 1.0
import "pages"

ApplicationWindow {
    id: app

    property var points: []
    property var reminders: []
    property var history: []
    property var settings: ({})
    property var nearby: null
    property var cardObj: null
    property string statusText: "gps_off"
    property bool gpsOn: false
    property string errorText: ""
    property int lastCardSeq: 0
    // Предупреждаем один раз за период с выключенным GPS. Флаг сбрасывается,
    // когда геолокация снова включается; это покрывает и случай, когда активное
    // напоминание появилось уже после выключения GPS.
    property bool gpsWarnShown: false

    // Живое состояние системы. В SFOS есть ДВА флага: locationEnabled — тот,
    // что переключается в шторке, и gpsEnabled — внутренний «GPS-позиционирование».
    // Когда Jack выключает GPS в шторке, выключается именно locationEnabled.
    LocationConfiguration {
        id: systemLocation
    }
    property bool lastSystemGps: false
    property bool gpsSynced: false

    function syncSystemGps() {
        if (typeof bridge === "undefined") return
        var on = systemLocation.locationEnabled
        if (gpsSynced && on === lastSystemGps) return
        console.log("GEO system: locationEnabled=" + systemLocation.locationEnabled
            + " gpsEnabled=" + systemLocation.gpsEnabled
            + " -> app " + (on ? "on" : "off"))
        gpsSynced = true
        lastSystemGps = on
        bridge.set_gps_on(on)
    }

    property Component mainPage: Component { MainPage { } }
    property Component pointsPage: Component { PointsPage { } }
    property Component pointPage: Component { PointPage { } }
    property Component reminderPage: Component { ReminderPage { } }
    property Component historyPage: Component { HistoryPage { } }
    property Component settingsPage: Component { SettingsPage { } }

    ConfigurationValue {
        id: firstRunSeen
        key: "/apps/harbour-georeminder/firstRunSeen"
        defaultValue: false
    }

    function statusLabel() {
        if (statusText === "watching") return qsTr("Сторожит · геолокация включена")
        // Оба выключенных состояния означают одно: переключатель в шторке
        // выключен. Чип GPS может при этом оставаться запита́нным.
        if (statusText === "gps_off" || statusText === "no_permission")
            return qsTr("Не сторожит · геолокация выключена")
        return qsTr("Не сторожит")
    }

    function triggerLabel(value) {
        if (value === "arrival") return qsTr("Прибытие")
        if (value === "departure") return qsTr("Уход")
        return qsTr("Оба")
    }

    function actionLabel(value) {
        if (value === "fired") return qsTr("сработало")
        if (value === "done") return qsTr("готово")
        return qsTr("отложено")
    }

    function formatTime(unixSecs) {
        var date = new Date(unixSecs * 1000)
        return ("0" + date.getHours()).slice(-2) + ":" + ("0" + date.getMinutes()).slice(-2)
    }

    function reminderStateText(reminder) {
        if (reminder.state === "done") {
            var at = reminder.done_at_unix_secs ? " · " + formatTime(reminder.done_at_unix_secs) : ""
            return qsTr("выполнено") + at
        }
        if (reminder.state === "snoozed" && reminder.until_unix_secs)
            return qsTr("отложено до") + " " + formatTime(reminder.until_unix_secs)
        return qsTr("активно")
    }

    function soundFile(sound) {
        if (sound === "double_beep") return "double_beep.wav"
        if (sound === "rising") return "rising.wav"
        if (sound === "urgent_beeps") return "urgent_beeps.wav"
        if (sound === "siren") return "siren.wav"
        if (sound === "bell") return "bell.wav"
        return "mi_la_la_la.wav"
    }

    function soundUrl(sound) {
        return Qt.resolvedUrl("sounds/" + soundFile(sound))
    }

    // Звук проигрывает только SoundEffect ниже: Notification.sound добавил бы
    // вторую копию того же WAV, и они наложились бы друг на друга.

    function playSound(sound) {
        if (sound === "double_beep") {
            soundDouble.stop()
            soundDouble.play()
        } else if (sound === "rising") {
            soundRising.stop()
            soundRising.play()
        } else if (sound === "urgent_beeps") {
            soundUrgent.stop()
            soundUrgent.play()
        } else if (sound === "siren") {
            soundSiren.stop()
            soundSiren.play()
        } else if (sound === "bell") {
            soundBell.stop()
            soundBell.play()
        } else {
            soundMi.stop()
            soundMi.play()
        }
    }

    function playVibration() {
        haptics.stop()
        haptics.start()
    }

    function stopAlert() {
        alertLoopTimer.stop()
        haptics.stop()
        soundMi.stop()
        soundDouble.stop()
        soundRising.stop()
        soundUrgent.stop()
        soundSiren.stop()
        soundBell.stop()
    }

    function activeReminderCount() {
        var count = 0
        for (var i = 0; i < reminders.length; ++i) {
            if (reminders[i].state !== "done") ++count
        }
        return count
    }

    function warnGpsOff() {
        if (gpsOn || settings.warn_gps_off === false || activeReminderCount() === 0 || gpsWarnShown) return
        gpsWarnShown = true
        var title = qsTr("GPS выключен")
        var body = qsTr("Активные напоминания не сработают, пока не включите геолокацию")
        gpsWarn.summary = title
        gpsWarn.body = body
        gpsWarn.previewSummary = title
        gpsWarn.previewBody = body
        gpsWarn.publish()
    }

    function refresh() {
        if (typeof bridge === "undefined") return
        try { points = JSON.parse(bridge.points) } catch (e) { points = [] }
        try { reminders = JSON.parse(bridge.reminders) } catch (e) { reminders = [] }
        try { history = JSON.parse(bridge.history) } catch (e) { history = [] }
        try { settings = JSON.parse(bridge.settings) } catch (e) { settings = ({}) }
        try { nearby = JSON.parse(bridge.nearby) } catch (e) { nearby = null }
        statusText = bridge.status
        gpsOn = bridge.gps_on
        errorText = bridge.error

        if (gpsOn) gpsWarnShown = false
        else warnGpsOff()

        var card = null
        try { card = JSON.parse(bridge.card) } catch (e) { card = null }
        if (card && card.seq !== lastCardSeq) {
            lastCardSeq = card.seq
            cardObj = card
            notify.summary = card.title
            notify.body = card.text
            notify.previewSummary = card.title
            notify.previewBody = card.text
            notify.publish()
            app.stopAlert()
            app.playSound(card.sound)
            if (card.vibrate) app.playVibration()
            if (card.alert_mode === "until_dismissed") alertLoopTimer.start()
            if (!cardDialog.active) cardDialog.open()
        }
    }

    function finishCard() {
        if (!cardObj) return
        app.stopAlert()
        if (cardObj.is_test) bridge.dismiss_card()
        else bridge.done(String(cardObj.reminder_id))
        cardObj = null
        app.refresh()
    }

    function snoozeCard(minutes) {
        if (!cardObj) return
        app.stopAlert()
        if (!cardObj.is_test) bridge.snooze(String(cardObj.reminder_id), String(minutes))
        else bridge.dismiss_card()
        cardObj = null
        app.refresh()
    }

    initialPage: Component { MainPage { } }

    cover: Component {
        CoverBackground {
            Column {
                anchors.centerIn: parent
                width: parent.width - 2 * Theme.paddingLarge
                spacing: Theme.paddingSmall

                Image {
                    anchors.horizontalCenter: parent.horizontalCenter
                    source: "image://theme/icon-m-location"
                }

                Label {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    text: app.nearby ? app.nearby.name + " · " + app.nearby.distance_m + " м"
                                     : qsTr("Локаций рядом нет")
                    font.pixelSize: Theme.fontSizeExtraSmall
                }
            }

            CoverActionList {
                CoverAction {
                    iconSource: "image://theme/icon-cover-new"
                    onTriggered: {
                        app.activate()
                        pageStack.push(app.reminderPage)
                    }
                }
                CoverAction {
                    iconSource: "image://theme/icon-cover-sync"
                    onTriggered: {
                        app.activate()
                        pageStack.push(app.settingsPage)
                    }
                }
            }
        }
    }

    KeepAlive {
        enabled: app.statusText === "watching" || cardDialog.active
    }

    PositionSource {
        id: positionSource
        active: app.gpsOn
        updateInterval: 5000
        onPositionChanged: {
            if (typeof bridge === "undefined") return
            if (!positionSource.position.latitudeValid || !positionSource.position.longitudeValid) return
            bridge.push_position(JSON.stringify({
                lat: positionSource.position.coordinate.latitude,
                lon: positionSource.position.coordinate.longitude,
                accuracy: positionSource.position.horizontalAccuracy
            }))
        }
    }

    SoundEffect { id: soundMi; source: app.soundUrl("mi_la_la_la") }
    SoundEffect { id: soundDouble; source: app.soundUrl("double_beep") }
    SoundEffect { id: soundRising; source: app.soundUrl("rising") }
    SoundEffect { id: soundUrgent; source: app.soundUrl("urgent_beeps") }
    SoundEffect { id: soundSiren; source: app.soundUrl("siren") }
    SoundEffect { id: soundBell; source: app.soundUrl("bell") }

    HapticsEffect {
        id: haptics
        attackIntensity: 0.0
        attackTime: 100
        intensity: 1.0
        duration: 350
        fadeIntensity: 0.0
        fadeTime: 100
    }

    Timer {
        id: alertLoopTimer
        interval: 3000
        repeat: true
        running: false
        onTriggered: {
            if (!cardObj || cardObj.alert_mode !== "until_dismissed") {
                stop()
                return
            }
            app.playSound(cardObj.sound)
            if (cardObj.vibrate) app.playVibration()
        }
    }

    Notification {
        id: notify
        appName: "harbour-georeminder"
        urgency: Notification.Normal
        onClicked: app.activate()
    }

    Notification {
        id: gpsWarn
        appName: "harbour-georeminder"
        urgency: Notification.Critical
        expireTimeout: 12000
        onClicked: app.activate()
    }

    Timer {
        interval: 1000
        repeat: true
        running: true
        onTriggered: {
            if (typeof bridge === "undefined") return
            syncSystemGps()
            bridge.poll()
            app.refresh()
        }
    }

    Dialog {
        id: introDialog
        SilicaFlickable {
            anchors.fill: parent
            contentHeight: introColumn.height

            Column {
                id: introColumn
                width: parent.width

                DialogHeader {
                    title: qsTr("GeoRemind")
                    acceptText: qsTr("Добавить локацию")
                    cancelText: qsTr("Позже")
                }

                Label {
                    x: Theme.horizontalPageMargin
                    width: parent.width - 2 * Theme.horizontalPageMargin
                    wrapMode: Text.Wrap
                    text: qsTr("GeoRemind работает по GPS. Разрешите геолокацию и добавьте первую локацию.")
                }
            }
        }
        onAccepted: {
            firstRunSeen.value = true
            firstRunSeen.sync()
            pageStack.push(app.pointPage)
        }
        onRejected: {
            firstRunSeen.value = true
            firstRunSeen.sync()
        }
    }

    Dialog {
        id: cardDialog
        SilicaFlickable {
            anchors.fill: parent
            contentHeight: cardColumn.height

            Column {
                id: cardColumn
                width: parent.width
                spacing: Theme.paddingMedium

                DialogHeader {
                    title: app.cardObj ? app.cardObj.title : ""
                    acceptText: qsTr("✓ Готово")
                    cancelText: qsTr("Закрыть")
                }

                Label {
                    x: Theme.horizontalPageMargin
                    width: parent.width - 2 * Theme.horizontalPageMargin
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeLarge
                    text: app.cardObj ? app.cardObj.text : ""
                }

                Label {
                    x: Theme.horizontalPageMargin
                    width: parent.width - 2 * Theme.horizontalPageMargin
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeExtraSmall
                    visible: text !== ""
                    text: app.cardObj && app.cardObj.effective_radius_m > 150
                          ? qsTr("Эффективный радиус %1 м — точность ниже").arg(app.cardObj.effective_radius_m)
                          : ""
                }

                Label {
                    x: Theme.horizontalPageMargin
                    width: parent.width - 2 * Theme.horizontalPageMargin
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeExtraSmall
                    visible: app.cardObj && !app.cardObj.gps_on
                    text: qsTr("GPS выключен — напоминание не сработает само")
                }

                ComboBox {
                    id: snoozeCombo
                    width: parent.width
                    label: qsTr("Отложить")
                    menu: ContextMenu {
                        MenuItem { text: "1 " + qsTr("мин") }
                        MenuItem { text: "5 " + qsTr("мин") }
                        MenuItem { text: "10 " + qsTr("мин") }
                        MenuItem { text: "15 " + qsTr("мин") }
                    }
                }

                Button {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Отложить")
                    onClicked: app.snoozeCard([1, 5, 10, 15][snoozeCombo.currentIndex])
                }
            }
        }
        onAccepted: app.finishCard()
        onRejected: {
            app.stopAlert()
            bridge.dismiss_card()
            cardObj = null
        }
    }

    Component.onCompleted: {
        if (typeof bridge === "undefined") return
        // Единственный источник истины — живой переключатель шторки.
        syncSystemGps()
        refresh()
        // Приложение могло запуститься уже с выключенной геолокацией — предупреждаем сразу.
        warnGpsOff()
        var args = Qt.application.arguments
        for (var i = 1; i < args.length; ++i) {
            var parsed = JSON.parse(bridge.parse_location(args[i]))
            if (!parsed.ok) continue
            pageStack.push(app.pointPage, {
                initialName: parsed.label,
                initialLat: parsed.lat,
                initialLon: parsed.lon,
                hasCoords: true
            })
        }
        if (!firstRunSeen.value && points.length === 0) introDialog.open()
    }
}

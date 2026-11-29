import QtQuick 2.6
import Sailfish.Silica 1.0

Dialog {
    id: page

    // Свайп вправо сохраняет напоминание, влево — отменяет.
    canAccept: textField.text.trim().length > 0 && app.points.length > 0

    onAccepted: {
        bridge.save_reminder(
            editId !== 0 ? String(editId) : "",
            textField.text, pointId(),
            String(selectedRadius), selectedTrigger, selectedRepeat, selectedSound,
            selectedAlertMode, selectedVibrate ? "true" : "false")
        app.refresh()
    }

    property int editId: 0
    property string editText: ""
    property int editPointId: 0
    property int editRadius: 150
    property string editTrigger: "arrival"
    property string editRepeat: "once"
    property string editSound: "mi_la_la_la"
    property string editAlertMode: "until_dismissed"
    property bool editVibrate: true

    property int selectedPointIndex: 0
    property int selectedRadius: 150
    property string selectedTrigger: "arrival"
    property string selectedRepeat: "once"
    property string selectedSound: "mi_la_la_la"
    property string selectedAlertMode: "until_dismissed"
    property bool selectedVibrate: true

    // Пока формы инициализируются, Silica меняет currentIndex сам; не даём
    // этим перезаписать значения, загруженные из сохранённого напоминания.
    property bool initializing: true

    readonly property var radiusValues: [50, 100, 150, 300, 500]
    readonly property var triggerValues: ["arrival", "departure", "both"]
    readonly property var repeatValues: ["every_time", "once"]
    readonly property var soundValues: [
        "mi_la_la_la", "double_beep", "rising", "urgent_beeps", "siren", "bell"
    ]
    readonly property var alertModeValues: ["once", "until_dismissed"]

    Component.onCompleted: {
        bridge.clear_error()
        selectedRadius = editId !== 0 ? editRadius : 150
        selectedTrigger = editId !== 0 ? editTrigger : "arrival"
        selectedRepeat = editId !== 0 ? editRepeat : "once"
        selectedSound = soundValues.indexOf(editSound) >= 0 ? editSound : soundValues[0]
        // Новые напоминания по умолчанию громкие: сигнал идёт до закрытия.
        selectedAlertMode = editId !== 0 && alertModeValues.indexOf(editAlertMode) >= 0
                            ? editAlertMode : alertModeValues[1]
        selectedVibrate = editId !== 0 ? editVibrate : true
        var ids = app.points.map(function(point) { return point.id })
        selectedPointIndex = editId !== 0 ? Math.max(0, ids.indexOf(editPointId)) : 0

        // Silica задаёт currentIndex внутри ComboBoxController при завершении
        // компонента и рвёт декларативную привязку. Восстанавливаем выбор явно.
        pointCombo.currentIndex = selectedPointIndex
        radiusCombo.currentIndex = Math.max(0, radiusValues.indexOf(selectedRadius))
        triggerCombo.currentIndex = Math.max(0, triggerValues.indexOf(selectedTrigger))
        repeatCombo.currentIndex = Math.max(0, repeatValues.indexOf(selectedRepeat))
        soundCombo.currentIndex = Math.max(0, soundValues.indexOf(selectedSound))
        alertModeCombo.currentIndex = Math.max(0, alertModeValues.indexOf(selectedAlertMode))
        vibrateSwitch.checked = selectedVibrate
        initializing = false
    }

    function pointId() {
        if (app.points.length === 0) return ""
        return String(app.points[Math.min(selectedPointIndex, app.points.length - 1)].id)
    }

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width
            spacing: Theme.paddingMedium

            DialogHeader {
                title: editId !== 0 ? qsTr("Изменить напоминание") : qsTr("Новое напоминание")
                acceptText: qsTr("Сохранить")
                cancelText: qsTr("Отмена")
            }

            TextField {
                id: textField
                width: parent.width
                placeholderText: qsTr("Например, Покормить собаку")
                label: qsTr("Текст")
                text: editText
            }

            ComboBox {
                id: pointCombo
                width: parent.width
                label: qsTr("Локация")
                enabled: app.points.length > 0
                menu: ContextMenu {
                    Repeater {
                        model: app.points
                        MenuItem { text: modelData.name }
                    }
                }
                onCurrentIndexChanged: {
                    if (!initializing && currentIndex >= 0) selectedPointIndex = currentIndex
                }
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Новая локация")
                onClicked: pageStack.push(app.pointPage)
            }

            ComboBox {
                id: radiusCombo
                width: parent.width
                label: qsTr("Радиус")
                menu: ContextMenu {
                    MenuItem { text: "50 " + qsTr("м") }
                    MenuItem { text: "100 " + qsTr("м") }
                    MenuItem { text: "150 " + qsTr("м") }
                    MenuItem { text: "300 " + qsTr("м") }
                    MenuItem { text: "500 " + qsTr("м") }
                }
                onCurrentIndexChanged: {
                    if (!initializing && currentIndex >= 0) selectedRadius = radiusValues[currentIndex]
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: {
                    var secs = String(app.settings.poll_interval || "s30")
                    var multiplier = secs === "s120" ? 3 : (secs === "s60" ? 2 : (secs === "s30" ? 1.5 : 1))
                    return selectedRadius + " м → " + Math.round(selectedRadius * multiplier)
                           + " м (" + qsTr("эффективный радиус") + ")"
                }
            }

            ComboBox {
                id: triggerCombo
                width: parent.width
                label: qsTr("Когда")
                menu: ContextMenu {
                    MenuItem { text: qsTr("Прибытие") }
                    MenuItem { text: qsTr("Уход") }
                    MenuItem { text: qsTr("Оба") }
                }
                onCurrentIndexChanged: {
                    if (!initializing && currentIndex >= 0) selectedTrigger = triggerValues[currentIndex]
                }
            }

            ComboBox {
                id: repeatCombo
                width: parent.width
                label: qsTr("Повтор")
                menu: ContextMenu {
                    MenuItem { text: qsTr("Каждый раз") }
                    MenuItem { text: qsTr("Один раз") }
                }
                onCurrentIndexChanged: {
                    if (!initializing && currentIndex >= 0) selectedRepeat = repeatValues[currentIndex]
                }
            }

            ComboBox {
                id: soundCombo
                width: parent.width
                label: qsTr("Звук")
                menu: ContextMenu {
                    MenuItem { text: qsTr("Ми + ля-ля-ля") }
                    MenuItem { text: qsTr("Двойной сигнал") }
                    MenuItem { text: qsTr("Восходящий") }
                    MenuItem { text: qsTr("Настойчивый") }
                    MenuItem { text: qsTr("Сирена") }
                    MenuItem { text: qsTr("Колокольчик") }
                }
                onCurrentIndexChanged: {
                    if (!initializing && currentIndex >= 0) selectedSound = soundValues[currentIndex]
                }
            }

            ComboBox {
                id: alertModeCombo
                width: parent.width
                label: qsTr("Сигнал")
                menu: ContextMenu {
                    MenuItem { text: qsTr("Один раз") }
                    MenuItem { text: qsTr("Пока не выключу") }
                }
                onCurrentIndexChanged: {
                    if (!initializing && currentIndex >= 0)
                        selectedAlertMode = alertModeValues[currentIndex]
                }
            }

            TextSwitch {
                id: vibrateSwitch
                width: parent.width
                text: qsTr("Вибрация")
                description: qsTr("Поможет заметить напоминание в кармане")
                checked: selectedVibrate
                onCheckedChanged: {
                    if (!initializing) selectedVibrate = checked
                }
            }

            Label {
                visible: app.errorText !== ""
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.errorColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: app.errorText
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Проверить")
                enabled: app.points.length > 0
                onClicked: {
                    var names = app.points.map(function(point) { return point.name })
                    bridge.preview_card(
                        textField.text || qsTr("Например, Покормить собаку"),
                        names[Math.min(selectedPointIndex, names.length - 1)] || "",
                        String(selectedRadius), selectedTrigger, selectedSound,
                        selectedAlertMode, selectedVibrate ? "true" : "false")
                }
            }
        }
    }
}

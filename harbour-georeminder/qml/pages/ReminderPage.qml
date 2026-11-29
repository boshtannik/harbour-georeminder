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
            String(selectedRadius), selectedTrigger, selectedRepeat, selectedSound)
        app.refresh()
    }

    property int editId: 0
    property string editText: ""
    property int editPointId: 0
    property int editRadius: 150
    property string editTrigger: "arrival"
    property string editRepeat: "every_time"
    property string editSound: "mi_la_la_la"

    property int selectedPointIndex: 0
    property int selectedRadius: 150
    property string selectedTrigger: "arrival"
    property string selectedRepeat: "every_time"
    property string selectedSound: "mi_la_la_la"

    readonly property var radiusValues: [50, 100, 150, 300, 500]
    readonly property var triggerValues: ["arrival", "departure", "both"]
    readonly property var repeatValues: ["every_time", "once"]
    readonly property var soundValues: ["mi_la_la_la", "double_beep", "rising"]

    Component.onCompleted: {
        bridge.clear_error()
        selectedRadius = editId !== 0 ? editRadius : 150
        selectedTrigger = editId !== 0 ? editTrigger : "arrival"
        selectedRepeat = editId !== 0 ? editRepeat : "every_time"
        selectedSound = soundValues.indexOf(editSound) >= 0 ? editSound : soundValues[0]
        var ids = app.points.map(function(point) { return point.id })
        selectedPointIndex = editId !== 0 ? Math.max(0, ids.indexOf(editPointId)) : 0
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
                label: qsTr("Точка")
                currentIndex: selectedPointIndex
                enabled: app.points.length > 0
                menu: ContextMenu {
                    Repeater {
                        model: app.points
                        MenuItem { text: modelData.name }
                    }
                }
                onCurrentIndexChanged: selectedPointIndex = currentIndex
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Новая точка")
                onClicked: pageStack.push(app.pointPage)
            }

            ComboBox {
                width: parent.width
                label: qsTr("Радиус")
                currentIndex: radiusValues.indexOf(selectedRadius)
                menu: ContextMenu {
                    MenuItem { text: "50 " + qsTr("м") }
                    MenuItem { text: "100 " + qsTr("м") }
                    MenuItem { text: "150 " + qsTr("м") }
                    MenuItem { text: "300 " + qsTr("м") }
                    MenuItem { text: "500 " + qsTr("м") }
                }
                onCurrentIndexChanged: selectedRadius = radiusValues[currentIndex]
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: {
                    var secs = String(app.settings.poll_interval || "s5")
                    var multiplier = secs === "s120" ? 3 : (secs === "s60" ? 2 : (secs === "s30" ? 1.5 : 1))
                    return selectedRadius + " м → " + Math.round(selectedRadius * multiplier)
                           + " м (" + qsTr("эффективный радиус") + ")"
                }
            }

            ComboBox {
                width: parent.width
                label: qsTr("Когда")
                currentIndex: triggerValues.indexOf(selectedTrigger)
                menu: ContextMenu {
                    MenuItem { text: qsTr("Прибытие") }
                    MenuItem { text: qsTr("Уход") }
                    MenuItem { text: qsTr("Оба") }
                }
                onCurrentIndexChanged: selectedTrigger = triggerValues[currentIndex]
            }

            ComboBox {
                width: parent.width
                label: qsTr("Повтор")
                currentIndex: repeatValues.indexOf(selectedRepeat)
                menu: ContextMenu {
                    MenuItem { text: qsTr("Каждый раз") }
                    MenuItem { text: qsTr("Один раз") }
                }
                onCurrentIndexChanged: selectedRepeat = repeatValues[currentIndex]
            }

            ComboBox {
                width: parent.width
                label: qsTr("Звук")
                currentIndex: soundValues.indexOf(selectedSound)
                menu: ContextMenu {
                    MenuItem { text: qsTr("Ми + ля-ля-ля") }
                    MenuItem { text: qsTr("Двойной сигнал") }
                    MenuItem { text: qsTr("Восходящий") }
                }
                onCurrentIndexChanged: {
                    if (currentIndex >= 0) selectedSound = soundValues[currentIndex]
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
                        String(selectedRadius), selectedTrigger, selectedSound)
                }
            }
        }
    }
}

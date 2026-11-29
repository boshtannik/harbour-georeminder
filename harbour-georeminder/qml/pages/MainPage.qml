import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    SilicaListView {
        id: list
        anchors.fill: parent
        model: app.reminders

        header: Column {
            width: list.width

            PageHeader { title: qsTr("GeoRemind") }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: app.statusText === "watching" ? Theme.highlightColor : Theme.secondaryColor
                text: app.statusLabel()
            }

            Button {
                visible: app.statusText !== "watching"
                anchors.horizontalCenter: parent.horizontalCenter
                text: app.statusText === "no_permission" ? qsTr("Разрешить") : qsTr("Включить GPS")
                onClicked: {
                    if (app.statusText === "no_permission") {
                        app.activate()
                        return
                    }
                    var result = bridge.enable_gps()
                    if (result !== "ok") Qt.openUrlExternally(bridge.gps_settings_url())
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: app.nearby ? app.nearby.name + " · " + app.nearby.distance_m + " м"
                                 : qsTr("Рядом нет точек")
            }

            SectionHeader { text: qsTr("Напоминания") }
        }

        delegate: ListItem {
            id: item
            width: list.width
            contentHeight: column.height + 2 * Theme.paddingMedium

            Column {
                id: column
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.paddingSmall

                Label {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: modelData.point_name + " → " + modelData.text
                }
                Label {
                    width: parent.width
                    wrapMode: Text.Wrap
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                    text: app.triggerLabel(modelData.trigger) + " · " + modelData.radius_m + " м"
                          + (modelData.state === "snoozed" ? " · " + qsTr("отложено") : "")
                }
            }

            onClicked: pageStack.push(app.reminderPage, {
                editId: modelData.id,
                editText: modelData.text,
                editPointId: modelData.point_id,
                editRadius: modelData.radius_m,
                editTrigger: modelData.trigger,
                editRepeat: modelData.repeat,
                editSound: modelData.sound,
                editAlertMode: modelData.alert_mode,
                editVibrate: modelData.vibrate
            })

            menu: ContextMenu {
                MenuItem {
                    text: qsTr("Проверить")
                    onClicked: bridge.preview_card(
                        modelData.text, modelData.point_name,
                        String(modelData.radius_m), modelData.trigger, modelData.sound,
                        modelData.alert_mode,
                        modelData.vibrate ? "true" : "false")
                }
                MenuItem {
                    text: qsTr("Удалить")
                    onClicked: {
                        bridge.delete_reminder(String(modelData.id))
                        app.refresh()
                    }
                }
            }
        }

        ViewPlaceholder {
            enabled: app.reminders.length === 0
            text: qsTr("Напоминаний нет")
            hintText: qsTr("Нажмите ＋ внизу экрана")
        }

        // Стандартное меню SFOS: потянуть вниз. Отдельной кнопки-меню нет.
        PullDownMenu {
            MenuItem { text: qsTr("История"); onClicked: pageStack.push(app.historyPage) }
            MenuItem { text: qsTr("Настройки"); onClicked: pageStack.push(app.settingsPage) }
            MenuItem { text: qsTr("Точки"); onClicked: pageStack.push(app.pointsPage) }
        }
    }

    IconButton {
        id: addButton
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.paddingLarge
        anchors.right: parent.right
        anchors.rightMargin: Theme.paddingLarge
        icon.source: "image://theme/icon-m-add"
        onClicked: pageStack.push(app.reminderPage)
    }
}

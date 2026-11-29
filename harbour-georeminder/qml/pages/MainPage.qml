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

            // Кнопка включения убрана по просьбе Jack: системный URL даёт
            // «неподдерживаемый URL». Оставляем только подсказку.
            Label {
                visible: app.statusText !== "watching"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                text: qsTr("Turn on location in device settings")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: app.nearby ? app.nearby.name + " · " + app.nearby.distance_m + " м"
                                 : qsTr("No locations nearby")
            }

            SectionHeader { text: qsTr("Reminders") }
        }

        delegate: ListItem {
            id: item
            width: list.width
            contentHeight: column.height + 2 * Theme.paddingMedium

            RemorseItem { id: remorse }

            Column {
                id: column
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.paddingSmall

                Label {
                    width: parent.width
                    wrapMode: Text.Wrap
                    color: modelData.state === "done" ? Theme.secondaryColor : Theme.primaryColor
                    text: modelData.point_name + " → " + modelData.text
                }
                Label {
                    width: parent.width
                    wrapMode: Text.Wrap
                    color: modelData.state === "done" ? Theme.secondaryHighlightColor : Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                    text: app.triggerLabel(modelData.trigger) + " · " + modelData.radius_m + " м"
                          + " · " + app.reminderStateText(modelData)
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
                    visible: modelData.state === "done"
                    text: qsTr("Back to work")
                    onClicked: {
                        bridge.reactivate_reminder(String(modelData.id))
                        app.refresh()
                    }
                }
                MenuItem {
                    text: qsTr("Test")
                    onClicked: bridge.preview_card(
                        modelData.text, modelData.point_name,
                        String(modelData.radius_m), modelData.trigger, modelData.sound,
                        modelData.alert_mode,
                        modelData.vibrate ? "true" : "false")
                }
                MenuItem {
                    text: qsTr("Delete")
                    onClicked: remorse.execute(item, qsTr("Deleting reminder"), function() {
                        bridge.delete_reminder(String(modelData.id))
                        app.refresh()
                    })
                }
            }
        }

        ViewPlaceholder {
            enabled: app.reminders.length === 0
            text: qsTr("No reminders")
            hintText: qsTr("Pull down to add a reminder")
        }

        // Jack: «О приложении» — самый первый пункт, «Добавить напоминание» — самый последний.
        PullDownMenu {
            MenuItem { text: qsTr("About"); onClicked: pageStack.push(app.aboutPage) }
            MenuItem { text: qsTr("History"); onClicked: pageStack.push(app.historyPage) }
            MenuItem { text: qsTr("Settings"); onClicked: pageStack.push(app.settingsPage) }
            MenuItem { text: qsTr("Locations"); onClicked: pageStack.push(app.pointsPage) }
            MenuItem { text: qsTr("Add reminder"); onClicked: pageStack.push(app.reminderPage) }
        }
    }
}

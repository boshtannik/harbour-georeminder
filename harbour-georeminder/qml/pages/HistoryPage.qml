import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    SilicaListView {
        id: list
        anchors.fill: parent
        model: app.history

        header: Column {
            width: list.width

            PageHeader { title: qsTr("История") }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Очистить историю")
                enabled: app.history.length > 0
                onClicked: confirmDialog.open()
            }

            SectionHeader { text: qsTr("События") }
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
                    text: modelData.point_name + " · " + modelData.text
                }
                Label {
                    width: parent.width
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                    text: app.formatTime(modelData.at_unix_secs) + " · "
                          + app.actionLabel(modelData.action)
                          + (modelData.snooze_minutes ? " " + modelData.snooze_minutes + " мин" : "")
                }
            }
        }

        ViewPlaceholder {
            enabled: app.history.length === 0
            text: qsTr("История пуста")
        }
    }

    Dialog {
        id: confirmDialog
        SilicaFlickable {
            anchors.fill: parent
            contentHeight: confirmColumn.height

            Column {
                id: confirmColumn
                width: parent.width
                spacing: Theme.paddingMedium

                DialogHeader {
                    title: qsTr("Очистить историю?")
                    acceptText: qsTr("Очистить")
                    cancelText: qsTr("Отмена")
                }

                Label {
                    x: Theme.horizontalPageMargin
                    width: parent.width - 2 * Theme.horizontalPageMargin
                    wrapMode: Text.Wrap
                    text: qsTr("Записи исчезнут из списка. Напоминания не изменятся.")
                }
            }
        }
        onAccepted: {
            bridge.clear_history()
            app.refresh()
        }
    }
}

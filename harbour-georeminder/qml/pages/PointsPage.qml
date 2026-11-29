import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    SilicaListView {
        id: list
        anchors.fill: parent
        model: app.points

        header: PageHeader { title: qsTr("Локации") }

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
                    text: modelData.name
                }
                Label {
                    width: parent.width
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                    text: modelData.lat.toFixed(5) + ", " + modelData.lon.toFixed(5)
                }
            }

            onClicked: pageStack.push(app.pointPage, {
                editId: modelData.id,
                initialName: modelData.name,
                initialLat: modelData.lat,
                initialLon: modelData.lon,
                hasCoords: true
            })

            menu: ContextMenu {
                MenuItem {
                    text: qsTr("Удалить")
                    onClicked: remorse.execute(item, qsTr("Удаление локации"), function() {
                        bridge.delete_point(String(modelData.id))
                        app.refresh()
                    })
                }
            }
        }

        ViewPlaceholder {
            enabled: app.points.length === 0
            text: qsTr("Локаций нет")
            hintText: qsTr("Потяните вниз, чтобы добавить локацию")
        }

        // Плюсика больше нет — добавление локации в вытягивающемся меню.
        PullDownMenu {
            MenuItem { text: qsTr("Добавить локацию"); onClicked: pageStack.push(app.pointPage) }
        }
    }
}

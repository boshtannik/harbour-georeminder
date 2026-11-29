import QtQuick 2.6
import Sailfish.Silica 1.0

Dialog {
    id: page

    property int editId: 0
    property string initialName: ""
    property real initialLat: 0
    property real initialLon: 0
    property bool hasCoords: false

    // Свайп вправо доступен, только когда есть имя и координаты.
    canAccept: nameField.text.trim().length > 0
               && latField.text.trim().length > 0
               && lonField.text.trim().length > 0

    onAccepted: {
        bridge.save_point(
            String(editId), nameField.text, latField.text, lonField.text)
        app.refresh()
    }

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width
            spacing: Theme.paddingMedium

            DialogHeader {
                title: editId !== 0 ? qsTr("Изменить точку") : qsTr("Новая точка")
                acceptText: qsTr("Сохранить")
                cancelText: qsTr("Отмена")
            }

            TextField {
                id: nameField
                width: parent.width
                placeholderText: qsTr("Например, Дом")
                label: qsTr("Имя")
                text: initialName
            }

            SectionHeader { text: qsTr("Координаты") }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                enabled: app.gpsOn
                text: qsTr("Моё местоположение")
                onClicked: {
                    var position = JSON.parse(bridge.current_position())
                    if (!position.ok) {
                        app.errorText = qsTr("Координаты ещё не получены")
                        return
                    }
                    latField.text = position.lat.toFixed(6)
                    lonField.text = position.lon.toFixed(6)
                }
            }

            Label {
                visible: !app.gpsOn
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("Включите GPS, чтобы взять текущее местоположение")
            }

            TextField {
                id: latField
                width: parent.width
                label: qsTr("Широта")
                placeholderText: "46.6247"
                text: hasCoords ? initialLat.toFixed(6) : ""
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                validator: DoubleValidator { bottom: -90; top: 90; decimals: 7 }
            }

            TextField {
                id: lonField
                width: parent.width
                label: qsTr("Долгота")
                placeholderText: "7.9916"
                text: hasCoords ? initialLon.toFixed(6) : ""
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                validator: DoubleValidator { bottom: -180; top: 180; decimals: 7 }
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Выбрать на карте")
                onClicked: {
                    // Открываем карту рядом с текущим местом, если оно уже известно.
                    var position = JSON.parse(bridge.current_position())
                    var url = position.ok
                        ? "geo:" + position.lat.toFixed(6) + "," + position.lon.toFixed(6) + "?z=15"
                        : "geo:0,0"
                    Qt.openUrlExternally(url)
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("В карте: найдите место → долгое нажатие на точку → «Поделиться» → GeoRemind. Мы возьмём только координаты и заполним поля; останется свайп вправо. Если карта не вернёт координаты — введите их вручную.")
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
        }
    }
}

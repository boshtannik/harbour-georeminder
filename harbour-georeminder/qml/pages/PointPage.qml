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

    function mapUrl() {
        if (latField.text.trim() === "" || lonField.text.trim() === "") return ""
        var lat = Number(latField.text)
        var lon = Number(lonField.text)
        if (!isFinite(lat) || !isFinite(lon)) return ""
        if (Math.abs(lat) > 90 || Math.abs(lon) > 180) return ""
        return "geo:" + lat + "," + lon + "?z=15"
    }

    // Одна скопированная строка -> оба поля. Вызывается при открытии новой
    // локации и кнопкой, если буфер успели изменить.
    function pasteCoordinates(automatic) {
        if (typeof bridge === "undefined" || typeof Clipboard === "undefined") return false
        var raw = String(Clipboard.text || "").trim()
        if (raw === "") return false
        var parsed = JSON.parse(bridge.parse_location(raw))
        if (!parsed.ok) {
            if (!automatic) app.errorText = qsTr("Не удалось разобрать координаты из буфера")
            return false
        }
        latField.text = parsed.lat.toFixed(6)
        lonField.text = parsed.lon.toFixed(6)
        if (nameField.text.trim() === "" && parsed.label !== "") nameField.text = parsed.label
        app.errorText = ""
        return true
    }

    Component.onCompleted: {
        if (editId === 0 && !hasCoords) pasteCoordinates(true)
    }

    onAccepted: {
        bridge.save_point(
            editId !== 0 ? String(editId) : "",
            nameField.text, latField.text, lonField.text)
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
                title: editId !== 0 ? qsTr("Изменить локацию") : qsTr("Новая локация")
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

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Вставить из буфера")
                onClicked: page.pasteCoordinates(false)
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

            Row {
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                spacing: Theme.paddingSmall

                Button {
                    width: (parent.width - parent.spacing) / 2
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

                Button {
                    width: (parent.width - parent.spacing) / 2
                    text: qsTr("Проверить на карте")
                    enabled: page.mapUrl() !== ""
                    onClicked: Qt.openUrlExternally(page.mapUrl())
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("Скопированную строку координат GeoRemind распознаёт сам: geo:, ссылку карты, «широта, долгота», градусы/минуты/секунды, геохэш или UTM. «Вставить из буфера» повторяет вставку. «Проверить на карте» покажет введённые координаты. Если разобрать не удалось — введите их вручную.")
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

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
            if (!automatic) app.errorText = qsTr("Could not parse coordinates from clipboard")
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
                title: editId !== 0 ? qsTr("Edit location") : qsTr("New location")
                acceptText: qsTr("Save")
                cancelText: qsTr("Cancel")
            }

            TextField {
                id: nameField
                width: parent.width
                placeholderText: qsTr("E.g. Home")
                label: qsTr("Name")
                text: initialName
            }

            SectionHeader { text: qsTr("Coordinates") }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                enabled: app.gpsOn
                text: qsTr("My location")
                onClicked: {
                    var position = JSON.parse(bridge.current_position())
                    if (!position.ok) {
                        app.errorText = qsTr("Position not received yet")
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
                text: qsTr("Turn on GPS to get your current position")
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Paste from clipboard")
                onClicked: page.pasteCoordinates(false)
            }

            TextField {
                id: latField
                width: parent.width
                label: qsTr("Latitude")
                placeholderText: "46.6247"
                text: hasCoords ? initialLat.toFixed(6) : ""
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                validator: DoubleValidator { bottom: -90; top: 90; decimals: 7 }
            }

            TextField {
                id: lonField
                width: parent.width
                label: qsTr("Longitude")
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
                    text: qsTr("Choose on map")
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
                    text: qsTr("Check on map")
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
                text: qsTr("GeoRemind recognises copied coordinates itself: geo:, a map link, «latitude, longitude», degrees/minutes/seconds, a geohash or UTM. «Paste from clipboard» repeats the paste. «Check on map» shows the entered coordinates. If parsing fails, enter them manually.")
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

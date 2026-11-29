import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: page.width
            spacing: Theme.paddingMedium

            PageHeader { title: qsTr("About") }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                text: qsTr("GeoRemind — geo reminders for Sailfish OS. No network, map or account: just text, coordinates and GPS.")
            }

            SectionHeader { text: qsTr("How to use") }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                text: qsTr("1. Add a location — from GPS, by coordinates or from a copied geo: link.")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                text: qsTr("2. Create a reminder: write the text, pick a location, radius and trigger — arrival, departure or both.")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                text: qsTr("3. Choose a sound, vibration and repeat. When you get close, a card and an alert appear. You can mark it done, snooze it or put it back to work.")
            }

            SectionHeader { text: qsTr("Important") }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                text: qsTr("GeoRemind must keep running in the background and must not be force-closed. Location must also be on in device settings — otherwise the watcher cannot track your position and the reminder will not fire.")
            }

            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("Version") + " " + bridge.app_version
            }
        }
    }
}

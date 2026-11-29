import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    readonly property var pollValues: [1, 5, 30, 60, 120]

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width
            spacing: Theme.paddingMedium

            PageHeader { title: qsTr("Settings") }

            ComboBox {
                width: parent.width
                label: qsTr("Poll interval")
                currentIndex: pollValues.indexOf(Number(String(app.settings.poll_interval || "s30").replace("s", "")))
                menu: ContextMenu {
                    MenuItem { text: "1 " + qsTr("s") }
                    MenuItem { text: "5 " + qsTr("s") }
                    MenuItem { text: "30 " + qsTr("s") }
                    MenuItem { text: "60 " + qsTr("s") }
                    MenuItem { text: "120 " + qsTr("s") }
                }
                onCurrentIndexChanged: {
                    if (currentIndex < 0) return
                    bridge.set_poll(String(pollValues[currentIndex]))
                    app.refresh()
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
                    var multipliers = { s1: "×1", s5: "×1", s30: "×1,5", s60: "×2", s120: "×3" }
                    var hints = {
                        s1: qsTr("accurate, drains battery quickly"),
                        s5: qsTr("almost as accurate, noticeably more economical"),
                        s30: qsTr("economical, entry detected with a delay"),
                        s60: qsTr("big saving, possible misses"),
                        s120: qsTr("maximum saving, misses likely")
                    }
                    return secs.replace("s", "") + " с · радиус "
                           + (multipliers[secs] || "×1") + " · " + (hints[secs] || hints.s5)
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("A larger radius compensates for the poll delay, but is no guarantee: GPS error can be 50–100 m or more. While moving fast, a reminder may not fire.")
            }

            TextSwitch {
                id: warnSwitch
                text: qsTr("Warn when GPS is off")
                checked: app.settings.warn_gps_off !== false
                onCheckedChanged: {
                    if (checked !== (app.settings.warn_gps_off !== false))
                        bridge.set_warn_gps_off(checked)
                }
            }

            SectionHeader { text: qsTr("About") }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("GeoRemind — geo reminders for Sailfish OS. No network, map or account: just text, coordinates and GPS.")
            }
        }
    }
}

import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    readonly property var pollValues: [1, 5, 30, 60]

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width
            spacing: Theme.paddingMedium

            PageHeader { title: qsTr("Настройки") }

            ComboBox {
                width: parent.width
                label: qsTr("Частота слежения")
                currentIndex: pollValues.indexOf(Number(String(app.settings.poll_interval || "s5").replace("s", "")))
                menu: ContextMenu {
                    MenuItem { text: "1 " + qsTr("с") }
                    MenuItem { text: "5 " + qsTr("с") }
                    MenuItem { text: "30 " + qsTr("с") }
                    MenuItem { text: "60 " + qsTr("с") }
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
                    var secs = String(app.settings.poll_interval || "s5")
                    var multiplier = secs === "s30" ? "×1,5" : (secs === "s60" ? "×2" : "×1")
                    var hint = secs === "s60" ? qsTr("максимальная экономия, возможны пропуски")
                             : secs === "s30" ? qsTr("экономно, вход заметим с задержкой")
                             : secs === "s1" ? qsTr("точно, батарея расходуется быстро")
                             : qsTr("почти так же точно, заметно экономнее")
                    return secs.replace("s", "") + " с · радиус " + multiplier + " · " + hint
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("Увеличение радиуса компенсирует задержку опроса, но не гарантию: ошибка GPS может быть 50–100 м и больше. При быстром движении напоминание может не сработать.")
            }

            TextSwitch {
                id: warnSwitch
                text: qsTr("Предупреждать о выключенном GPS")
                checked: app.settings.warn_gps_off !== false
                onCheckedChanged: {
                    if (checked !== (app.settings.warn_gps_off !== false))
                        bridge.set_warn_gps_off(checked)
                }
            }

            SectionHeader { text: qsTr("О приложении") }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("GeoRemind — гео-напоминания для Sailfish OS. Без сети, карты и аккаунта: только текст, координаты и GPS.")
            }
        }
    }
}

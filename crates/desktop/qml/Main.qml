import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import QtMultimedia
import app.subsgen 1.0

ApplicationWindow {
    id: window
    width: 1460
    height: 960
    minimumWidth: 1100
    minimumHeight: 780
    visible: true
    title: snapshot && activePage === "editor"
        ? snapshot.project.title + " — SubsGen"
        : "SubsGen — Local Subtitles"

    // ─── Soft Botanical / Pastel Sage Theme Palette ───────────────────────────
    readonly property color bgCanvas:      "#F2F7F3"   // Calm pastel sage canvas
    readonly property color bgHeader:      "#FAFDFB"   // Airy light header bar
    readonly property color bgCard:        "#FFFFFF"   // Crisp elevated white cards
    readonly property color bgSubtle:      "#E8F1EB"   // Soft mint-sage surface / pills
    readonly property color bgHover:       "#DCEBE1"   // Hover tint
    readonly property color bgSelected:    "#CDE5D6"   // Active selection tint
    readonly property color borderSubtle:  "#D6E4DA"   // Delicate sage hairline
    readonly property color borderStrong:  "#B2CCB9"   // Input & focusable border
    readonly property color accent:        "#2D7A56"   // Primary forest-sage action
    readonly property color accentHover:   "#236345"   // Primary hover
    readonly property color accentPressed: "#1B4E36"   // Primary pressed
    readonly property color accentSoft:    "#D7EFE0"   // Pastel green badge fill
    readonly property color accentInk:     "#1B5439"   // High-contrast badge ink
    readonly property color inkPrimary:    "#18261F"   // Deep botanical charcoal
    readonly property color inkSecondary:  "#4A6155"   // Secondary copy
    readonly property color inkMuted:      "#768D81"   // Muted captions
    readonly property color warnBg:        "#FEF6E4"   // Soft amber callout
    readonly property color warnBorder:    "#F2CF82"
    readonly property color warnInk:       "#8A5A00"
    readonly property color lowConfBg:       "#FFF5EB"   // Soft orange low-confidence card
    readonly property color lowConfHover:    "#FFE9D2"   // Low-confidence hover tint
    readonly property color lowConfSelected: "#FDE0C2"   // Low-confidence selected tint
    readonly property color lowConfBorder:   "#F59E0B"   // Low-confidence orange border
    readonly property color lowConfBar:      "#EA580C"   // Low-confidence left accent bar
    readonly property color lowConfBadgeBg:  "#FFEDD5"   // Low-confidence pill fill
    readonly property color lowConfBadgeInk: "#C2410C"   // High-contrast orange ink
    readonly property color dangerBg:      "#FDECEC"
    readonly property color dangerBorder:  "#F5B8B8"
    readonly property color danger:        "#C53030"
    readonly property color dangerHover:   "#A52222"
    readonly property color cinemaBg:      "#0F1512"   // Video theater stage

    readonly property string uiFont: Qt.platform.os === "osx"
        ? ".AppleSystemUIFont"
        : (Qt.platform.os === "windows" ? "Segoe UI" : "Inter")

    color: bgCanvas
    font.family: uiFont
    font.pixelSize: 13

    palette.window: bgCanvas
    palette.windowText: inkPrimary
    palette.base: bgCard
    palette.alternateBase: bgSubtle
    palette.text: inkPrimary
    palette.button: bgCard
    palette.buttonText: inkPrimary
    palette.highlight: accent
    palette.highlightedText: "#FFFFFF"
    palette.placeholderText: inkMuted

    // ─── Reusable Modern Controls ─────────────────────────────────────────────
    component PrimaryButton: Button {
        id: pBtn
        implicitHeight: 34
        leftPadding: 14
        rightPadding: 14
        font.family: window.uiFont
        font.pixelSize: 13
        font.weight: Font.Medium
        hoverEnabled: true
        contentItem: Text {
            text: pBtn.text
            font: pBtn.font
            color: pBtn.enabled ? "#FFFFFF" : "#F3F7F4"
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        background: Rectangle {
            radius: 8
            color: !pBtn.enabled ? "#9CC2AE"
                : pBtn.down ? window.accentPressed
                : pBtn.hovered ? window.accentHover
                : window.accent
            Behavior on color { ColorAnimation { duration: 100 } }
        }
    }

    component SecondaryButton: Button {
        id: sBtn
        implicitHeight: 34
        leftPadding: 13
        rightPadding: 13
        font.family: window.uiFont
        font.pixelSize: 13
        font.weight: Font.Medium
        hoverEnabled: true
        contentItem: Text {
            text: sBtn.text
            font: sBtn.font
            color: sBtn.enabled ? window.inkPrimary : window.inkMuted
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        background: Rectangle {
            radius: 8
            color: !sBtn.enabled ? window.bgSubtle
                : sBtn.down ? window.bgSelected
                : sBtn.hovered ? window.bgHover
                : window.bgCard
            border.color: sBtn.hovered && sBtn.enabled ? window.borderStrong : window.borderSubtle
            border.width: 1
            Behavior on color { ColorAnimation { duration: 100 } }
        }
    }

    component GhostButton: Button {
        id: gBtn
        implicitHeight: 32
        leftPadding: 10
        rightPadding: 10
        font.family: window.uiFont
        font.pixelSize: 13
        font.weight: Font.Medium
        hoverEnabled: true
        contentItem: Text {
            text: gBtn.text
            font: gBtn.font
            color: gBtn.enabled ? window.inkSecondary : window.inkMuted
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        background: Rectangle {
            radius: 8
            color: !gBtn.enabled ? "transparent"
                : gBtn.down ? window.bgSelected
                : gBtn.hovered ? window.bgSubtle
                : "transparent"
            Behavior on color { ColorAnimation { duration: 100 } }
        }
    }

    component DangerButton: Button {
        id: dBtn
        implicitHeight: 34
        leftPadding: 14
        rightPadding: 14
        font.family: window.uiFont
        font.pixelSize: 13
        font.weight: Font.Medium
        hoverEnabled: true
        contentItem: Text {
            text: dBtn.text
            font: dBtn.font
            color: "#FFFFFF"
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            radius: 8
            color: !dBtn.enabled ? "#E5A0A0"
                : dBtn.down ? "#8E1B1B"
                : dBtn.hovered ? window.dangerHover
                : window.danger
            Behavior on color { ColorAnimation { duration: 100 } }
        }
    }

    component StyledField: TextField {
        id: sField
        implicitHeight: 34
        leftPadding: 11
        rightPadding: 11
        font.family: window.uiFont
        font.pixelSize: 13
        color: window.inkPrimary
        placeholderTextColor: window.inkMuted
        selectionColor: window.accentSoft
        selectedTextColor: window.inkPrimary
        background: Rectangle {
            radius: 8
            color: sField.enabled ? window.bgCard : window.bgSubtle
            border.color: sField.activeFocus ? window.accent : window.borderSubtle
            border.width: sField.activeFocus ? 1.5 : 1
        }
    }

    component Dropdown: ComboBox {
        id: dropdown
        implicitHeight: 34
        leftPadding: 11
        rightPadding: 28
        hoverEnabled: true
        font.family: window.uiFont
        font.pixelSize: 13
        contentItem: Text {
            text: dropdown.displayText
            font: dropdown.font
            color: dropdown.enabled ? window.inkPrimary : window.inkMuted
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        indicator: Text {
            x: dropdown.width - width - 10
            y: (dropdown.height - height) / 2
            text: "▾"
            font.pixelSize: 12
            color: window.inkSecondary
        }
        background: Rectangle {
            radius: 8
            color: !dropdown.enabled ? window.bgSubtle
                : dropdown.hovered || dropdown.down ? window.bgHeader
                : window.bgCard
            border.color: dropdown.visualFocus || dropdown.down ? window.accent : window.borderSubtle
            border.width: dropdown.visualFocus ? 1.5 : 1
        }
        popup: Popup {
            y: dropdown.height + 4
            width: Math.max(dropdown.width, 190)
            implicitHeight: Math.min(contentItem.implicitHeight + 12, 320)
            padding: 6
            background: Rectangle {
                radius: 10
                color: window.bgCard
                border.color: window.borderSubtle
                border.width: 1
            }
            contentItem: ListView {
                clip: true
                implicitHeight: contentHeight
                model: dropdown.popup.visible ? dropdown.delegateModel : null
                currentIndex: dropdown.highlightedIndex
                ScrollIndicator.vertical: ScrollIndicator {}
            }
        }
        delegate: ItemDelegate {
            id: option
            required property int index
            width: ListView.view ? ListView.view.width : dropdown.width
            implicitHeight: 32
            text: dropdown.textAt(index)
            highlighted: dropdown.highlightedIndex === index
            hoverEnabled: true
            property bool emphasized: highlighted || hovered || down
            contentItem: Text {
                text: option.text
                textFormat: Text.PlainText
                font.family: dropdown.font.family
                font.pixelSize: dropdown.font.pixelSize
                font.weight: dropdown.currentIndex === option.index ? Font.DemiBold : Font.Normal
                color: option.emphasized ? window.accentInk : window.inkPrimary
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }
            background: Rectangle {
                radius: 6
                color: option.emphasized ? window.accentSoft : "transparent"
            }
        }
    }

    component StyledCheckBox: CheckBox {
        id: sCheck
        hoverEnabled: true
        font.family: window.uiFont
        font.pixelSize: 13
        spacing: 7
        indicator: Rectangle {
            implicitWidth: 18
            implicitHeight: 18
            x: sCheck.leftPadding
            y: parent.height / 2 - height / 2
            radius: 5
            color: sCheck.checked ? window.accent : window.bgCard
            border.color: sCheck.checked ? window.accent : (sCheck.hovered ? window.accent : window.borderStrong)
            border.width: 1.5
            Text {
                anchors.centerIn: parent
                text: "✓"
                color: "#FFFFFF"
                font.pixelSize: 11
                font.bold: true
                visible: sCheck.checked
            }
        }
        contentItem: Text {
            text: sCheck.text
            font: sCheck.font
            color: sCheck.enabled ? window.inkPrimary : window.inkMuted
            verticalAlignment: Text.AlignVCenter
            leftPadding: sCheck.indicator.width + sCheck.spacing
        }
    }

    component StyledSlider: Slider {
        id: sSlider
        implicitHeight: 26
        background: Rectangle {
            x: sSlider.leftPadding
            y: sSlider.topPadding + sSlider.availableHeight / 2 - height / 2
            width: sSlider.availableWidth
            height: 5
            radius: 3
            color: window.bgSubtle
            Rectangle {
                width: sSlider.visualPosition * parent.width
                height: parent.height
                radius: 3
                color: window.accent
            }
        }
        handle: Rectangle {
            x: sSlider.leftPadding + sSlider.visualPosition * (sSlider.availableWidth - width)
            y: sSlider.topPadding + sSlider.availableHeight / 2 - height / 2
            width: sSlider.pressed ? 16 : 14
            height: sSlider.pressed ? 16 : 14
            radius: width / 2
            color: "#FFFFFF"
            border.color: window.accent
            border.width: 2.5
        }
    }

    component StyledSpinBox: SpinBox {
        id: sSpin
        implicitHeight: 34
        editable: true
        font.family: window.uiFont
        font.pixelSize: 13
        background: Rectangle {
            radius: 8
            color: window.bgCard
            border.color: sSpin.activeFocus ? window.accent : window.borderSubtle
            border.width: 1
        }
        contentItem: TextInput {
            text: sSpin.textFromValue(sSpin.value, sSpin.locale)
            font: sSpin.font
            color: window.inkPrimary
            horizontalAlignment: Qt.AlignHCenter
            verticalAlignment: Qt.AlignVCenter
            readOnly: !sSpin.editable
            validator: sSpin.validator
            inputMethodHints: Qt.ImhFormattedNumbersOnly
        }
        up.indicator: Rectangle {
            x: parent.width - width
            height: parent.height
            width: 28
            radius: 8
            color: sSpin.up.pressed ? window.bgSelected : (sSpin.up.hovered ? window.bgSubtle : "transparent")
            Text { anchors.centerIn: parent; text: "+"; color: window.inkPrimary; font.bold: true }
        }
        down.indicator: Rectangle {
            x: 0
            height: parent.height
            width: 28
            radius: 8
            color: sSpin.down.pressed ? window.bgSelected : (sSpin.down.hovered ? window.bgSubtle : "transparent")
            Text { anchors.centerIn: parent; text: "−"; color: window.inkPrimary; font.bold: true }
        }
    }

    component StatusPill: Rectangle {
        property string statusText: ""
        property bool isSuccess: statusText === "ready" || statusText === "transcribed"
        property bool isWarn: statusText.indexOf("review") >= 0
        implicitHeight: 22
        implicitWidth: pillLbl.implicitWidth + 16
        radius: 11
        color: isSuccess ? window.accentSoft : (isWarn ? window.warnBg : window.bgSubtle)
        border.color: isSuccess ? "#B6DEC6" : (isWarn ? window.warnBorder : window.borderSubtle)
        border.width: 1
        Text {
            id: pillLbl
            anchors.centerIn: parent
            text: parent.statusText.replace(/_/g, " ")
            font.family: window.uiFont
            font.pixelSize: 11
            font.weight: Font.DemiBold
            color: parent.isSuccess ? window.accentInk : (parent.isWarn ? window.warnInk : window.inkSecondary)
        }
    }

    component ModalDialog: Dialog {
        modal: true
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        padding: 22
        topPadding: 18
        bottomPadding: 20
        Overlay.modal: Rectangle { color: "#5518261F" }
        background: Rectangle {
            radius: 14
            color: window.bgCard
            border.color: window.borderSubtle
            border.width: 1
        }
        header: Rectangle {
            implicitHeight: 54
            color: "transparent"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 22
                anchors.rightMargin: 16
                Text {
                    text: title
                    font.family: window.uiFont
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    color: window.inkPrimary
                    Layout.fillWidth: true
                }
                GhostButton {
                    text: "✕"
                    implicitWidth: 30
                    implicitHeight: 30
                    onClicked: close()
                }
            }
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: window.borderSubtle
            }
        }
    }

    component StyledMenu: Menu {
        id: sMenu
        padding: 6
        implicitWidth: 230
        background: Rectangle {
            implicitWidth: 230
            radius: 10
            color: window.bgCard
            border.color: window.borderSubtle
            border.width: 1
        }
        delegate: MenuItem {
            id: mItem
            implicitWidth: 218
            implicitHeight: 34
            leftPadding: 12
            rightPadding: 12
            hoverEnabled: true
            property bool isDanger: mItem.text.indexOf("Delete") >= 0
            property bool isActive: (mItem.highlighted || mItem.hovered) && mItem.enabled
            contentItem: Text {
                text: mItem.text
                font.family: window.uiFont
                font.pixelSize: 13
                font.weight: mItem.isActive ? Font.Medium : Font.Normal
                color: !mItem.enabled ? window.inkMuted
                    : mItem.isDanger ? window.danger
                    : mItem.isActive ? window.accentInk
                    : window.inkPrimary
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }
            background: Rectangle {
                radius: 6
                color: !mItem.isActive ? "transparent"
                    : mItem.isDanger ? window.dangerBg
                    : window.accentSoft
            }
        }
    }

    component TargetLanguagePicker: ColumnLayout {
        id: langPicker
        property var selectedCodes: []
        property var availableLanguages: window.availableTranslationLanguages()
        property bool controlsEnabled: true
        property string searchQuery: ""
        signal selectionUpdated(var codes)

        spacing: 8

        property var remainingOptions: {
            var q = searchQuery.trim().toLowerCase()
            var out = [{code: "", label: "+ Add language…"}]
            var list = availableLanguages || []
            for (var i = 0; i < list.length; i++) {
                var item = list[i]
                if (selectedCodes.indexOf(item.code) >= 0) continue
                if (q && item.label.toLowerCase().indexOf(q) < 0 && item.code.toLowerCase().indexOf(q) < 0) continue
                out.push(item)
            }
            return out
        }

        function addCode(code) {
            if (!code || selectedCodes.indexOf(code) >= 0) return
            var next = selectedCodes.slice()
            next.push(code)
            selectedCodes = next
            selectionUpdated(next)
        }

        function removeCode(code) {
            var next = selectedCodes.filter(function(c) { return c !== code })
            selectedCodes = next
            selectionUpdated(next)
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: Math.max(42, chipFlow.implicitHeight + 14)
            radius: 8
            color: window.bgCanvas
            border.color: window.borderSubtle
            border.width: 1

            Flow {
                id: chipFlow
                anchors.fill: parent
                anchors.margins: 7
                spacing: 6

                Repeater {
                    model: langPicker.selectedCodes
                    Rectangle {
                        required property string modelData
                        height: 26
                        width: chipRow.implicitWidth + 14
                        radius: 13
                        color: window.accentSoft
                        border.color: "#B6DEC6"
                        border.width: 1

                        RowLayout {
                            id: chipRow
                            anchors.centerIn: parent
                            spacing: 6
                            Text {
                                text: window.languageName(modelData)
                                font.family: window.uiFont
                                font.pixelSize: 12
                                font.weight: Font.Medium
                                color: window.accentInk
                            }
                            Rectangle {
                                width: 16
                                height: 16
                                radius: 8
                                color: rmMouse.containsMouse ? "#BCE2CC" : "transparent"
                                Text {
                                    anchors.centerIn: parent
                                    text: "✕"
                                    font.pixelSize: 9
                                    font.bold: true
                                    color: window.accentInk
                                }
                                MouseArea {
                                    id: rmMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: langPicker.controlsEnabled
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: langPicker.removeCode(modelData)
                                }
                            }
                        }
                    }
                }

                Text {
                    visible: langPicker.selectedCodes.length === 0
                    text: "No translation languages selected (original subtitles only)"
                    font.family: window.uiFont
                    font.pixelSize: 12
                    color: window.inkMuted
                    height: 26
                    verticalAlignment: Text.AlignVCenter
                    leftPadding: 4
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            StyledField {
                Layout.preferredWidth: 155
                implicitHeight: 32
                placeholderText: "Filter languages…"
                text: langPicker.searchQuery
                enabled: langPicker.controlsEnabled
                onTextEdited: langPicker.searchQuery = text
            }
            Dropdown {
                id: addLangCombo
                Layout.fillWidth: true
                implicitHeight: 32
                enabled: langPicker.controlsEnabled && langPicker.remainingOptions.length > 1
                model: langPicker.remainingOptions
                textRole: "label"
                valueRole: "code"
                currentIndex: 0
                onActivated: {
                    var chosen = currentValue
                    if (chosen) {
                        langPicker.addCode(chosen)
                        langPicker.searchQuery = ""
                    }
                    Qt.callLater(function() { addLangCombo.currentIndex = 0 })
                }
            }
        }
    }

    // ─── Native Menu Bar ──────────────────────────────────────────────────────
    menuBar: MenuBar {
        Menu {
            title: "&File"
            Action {
                text: "Open Video…"
                shortcut: StandardKey.Open
                enabled: !appState.busy
                onTriggered: videoDialog.open()
            }
            Action {
                text: "Batch Queue…"
                shortcut: "Ctrl+Shift+B"
                enabled: !appState.busy
                onTriggered: openBatchQueueDialog()
            }
            Action {
                text: "Import Subtitles (.srt / .vtt / .ass / MKV)…"
                shortcut: "Ctrl+I"
                enabled: !!snapshot && !appState.busy
                onTriggered: openImportSubtitlesDialog()
            }
            Action {
                text: "Export Subtitles…"
                shortcut: "Ctrl+E"
                enabled: !!snapshot && cues.length > 0 && !appState.busy
                onTriggered: exportSettings.open()
            }
            MenuSeparator {}
            Action {
                text: "Database Backup…"
                enabled: !appState.busy
                onTriggered: backupDialog.open()
            }
            MenuSeparator {}
            Action {
                text: "Quit"
                shortcut: StandardKey.Quit
                onTriggered: window.close()
            }
        }
        Menu {
            title: "&Edit"
            Action {
                text: "Undo"
                shortcut: StandardKey.Undo
                enabled: !!snapshot && !appState.busy
                onTriggered: send({action: "undo", project: snapshot.project.id})
            }
            Action {
                text: "Redo"
                shortcut: StandardKey.Redo
                enabled: !!snapshot && !appState.busy
                onTriggered: send({action: "redo", project: snapshot.project.id})
            }
            MenuSeparator {}
            Action {
                text: "Find & Replace…"
                shortcut: "Ctrl+F"
                enabled: !!snapshot && cues.length > 0 && !appState.busy
                onTriggered: findReplaceDialog.open()
            }
            Action {
                text: "Shift Timings…"
                shortcut: "Ctrl+Shift+T"
                enabled: !!snapshot && cues.length > 0 && !appState.busy
                onTriggered: shiftDialog.open()
            }
            MenuSeparator {}
            Action {
                text: "Split Cue at Playhead"
                shortcut: "Ctrl+K"
                enabled: !!currentCue && !appState.busy
                onTriggered: splitCurrentCue()
            }
            Action {
                text: "Merge with Next Cue"
                shortcut: "Ctrl+Shift+M"
                enabled: !!currentCue && selected >= 0 && selected + 1 < cues.length && !appState.busy
                onTriggered: mergeCurrentCue()
            }
            Action {
                text: "Add Cue at Playhead"
                shortcut: "Ctrl+N"
                enabled: !!snapshot && !appState.busy
                onTriggered: insertCueAtPlayhead()
            }
            Action {
                text: "Delete Selected Cue"
                enabled: !!currentCue && !appState.busy
                onTriggered: deleteCurrentCue()
            }
            MenuSeparator {}
            Action {
                text: "Next Low-Confidence Cue"
                shortcut: "Ctrl+Shift+L"
                enabled: !!snapshot && lowConfidenceCount > 0
                onTriggered: jumpToNextLowConfidence()
            }
        }
        Menu {
            title: "&Project"
            Action {
                text: "Process Subtitles"
                shortcut: "Ctrl+R"
                enabled: !!snapshot && !appState.busy && appState.media_state === "available"
                onTriggered: process(null)
            }
            Action {
                text: "Re-transcribe Full Video…"
                enabled: !!snapshot && cues.length > 0 && !appState.busy && !dirty
                onTriggered: retranscribeDialog.open()
            }
            Action {
                text: "Relink Source Video…"
                enabled: !!snapshot && !appState.busy
                onTriggered: relinkDialog.open()
            }
            Action {
                text: "Clear Project Cache"
                enabled: !!snapshot && !appState.busy
                onTriggered: send({action: "clear_cache", project: snapshot.project.id})
            }
            MenuSeparator {}
            Action {
                text: "Delete Project…"
                enabled: !!snapshot && !appState.busy
                onTriggered: confirmRemoveProject(snapshot.project.id, snapshot.project.title)
            }
        }
        Menu {
            title: "&View"
            Action {
                text: "Library"
                shortcut: "Ctrl+1"
                onTriggered: activePage = "library"
            }
            Action {
                text: "Editor"
                shortcut: "Ctrl+2"
                enabled: !!snapshot
                onTriggered: activePage = "editor"
            }
            MenuSeparator {}
            Action {
                text: "Models…"
                shortcut: "Ctrl+M"
                onTriggered: modelsDialog.open()
            }
            Action {
                text: "Quick Setup Wizard…"
                onTriggered: onboardingDialog.open()
            }
            Action {
                text: "Processing Settings…"
                shortcut: StandardKey.Preferences
                onTriggered: settingsDialog.open()
            }
        }
    }

    // ─── Application State & Logic ────────────────────────────────────────────
    Backend { id: backend }
    MediaDevices { id: playbackDevices }

    property string activePage: "library"   // "library" | "editor"
    property string libraryFilter: "all"    // "all" | "ready" | "imported"
    property string cueSearch: ""
    property bool onlyLowConfidence: false
    property bool onlyWarnings: false
    readonly property real lowConfidenceThreshold: 0.65
    property string seenPreflight: ""
    property var appState: JSON.parse(backend.state)
    property var snapshot: appState.snapshot
    property var cues: snapshot ? snapshot.cues : []
    property var speakers: snapshot && snapshot.speakers ? snapshot.speakers : []
    property var editedSpeakerIds: []
    property bool speakerAssignmentChanged: false
    property int selected: -1
    property string track: "source"
    property string exportLanguage: "source"
    property string exportFormat: "srt"
    property bool editorLoading: false
    property bool dirty: false
    property bool closeAfterSave: false
    property string overlay: ""
    property color overlayColor: "white"
    property string activeCueId: ""
    property string colorPickerSpeakerId: ""
    property string pendingRemoveModelId: ""
    property string pendingRemoveModelName: ""
    property string pendingRemoveProjectId: ""
    property string pendingRemoveProjectTitle: ""
    property string importSubTarget: "source"
    property string importSubLang: "es"
    property bool waveZoomed: true
    property string lastHandledSelectCueId: ""
    property var selectedBatchIds: []
    property var pendingBatchImportUrls: []
    property string lastHandledImportedIds: ""
    readonly property var speakerPalette: [
        "#FFE066", "#74C0FC", "#8CE99A", "#FFA94D",
        "#F783AC", "#B197FC", "#66D9E8", "#FF8787"
    ]
    property double startedAt: 0
    property double elapsedSeconds: 0
    property double stageStartedAt: 0
    property string previousStage: ""
    property bool pendingPreviewPrime: false
    property real pendingSeekMs: -1
    property string selectedAsrId: appState.settings ? appState.settings.asr_model : "whisper-small"
    property string selectedTranslationId: appState.settings ? appState.settings.translation_model : "m2m100-418m"

    readonly property var languageCatalog: [
        {code: "en", name: "English"},
        {code: "es", name: "Spanish"},
        {code: "he", name: "Hebrew"},
        {code: "fr", name: "French"},
        {code: "de", name: "German"},
        {code: "it", name: "Italian"},
        {code: "pt", name: "Portuguese"},
        {code: "ru", name: "Russian"},
        {code: "zh", name: "Chinese"},
        {code: "ja", name: "Japanese"},
        {code: "ko", name: "Korean"},
        {code: "ar", name: "Arabic"},
        {code: "hi", name: "Hindi"},
        {code: "nl", name: "Dutch"},
        {code: "pl", name: "Polish"},
        {code: "tr", name: "Turkish"},
        {code: "uk", name: "Ukrainian"},
        {code: "sv", name: "Swedish"},
        {code: "cs", name: "Czech"},
        {code: "da", name: "Danish"},
        {code: "fi", name: "Finnish"},
        {code: "el", name: "Greek"},
        {code: "hu", name: "Hungarian"},
        {code: "no", name: "Norwegian"},
        {code: "ro", name: "Romanian"},
        {code: "bg", name: "Bulgarian"},
        {code: "hr", name: "Croatian"},
        {code: "sk", name: "Slovak"},
        {code: "sl", name: "Slovenian"},
        {code: "sr", name: "Serbian"},
        {code: "et", name: "Estonian"},
        {code: "lv", name: "Latvian"},
        {code: "lt", name: "Lithuanian"},
        {code: "vi", name: "Vietnamese"},
        {code: "id", name: "Indonesian"},
        {code: "ms", name: "Malay"},
        {code: "th", name: "Thai"},
        {code: "fa", name: "Persian"},
        {code: "ur", name: "Urdu"},
        {code: "bn", name: "Bengali"},
        {code: "ta", name: "Tamil"},
        {code: "tl", name: "Tagalog"},
        {code: "ca", name: "Catalan"},
        {code: "gl", name: "Galician"},
        {code: "sw", name: "Swahili"},
        {code: "af", name: "Afrikaans"},
        {code: "is", name: "Icelandic"},
        {code: "sq", name: "Albanian"},
        {code: "ka", name: "Georgian"},
        {code: "hy", name: "Armenian"},
        {code: "az", name: "Azerbaijani"},
        {code: "kk", name: "Kazakh"},
        {code: "uz", name: "Uzbek"},
        {code: "mk", name: "Macedonian"},
        {code: "be", name: "Belarusian"},
        {code: "cy", name: "Welsh"},
        {code: "ga", name: "Irish"}
    ]

    property var currentCue: selected >= 0 && selected < cues.length ? cues[selected] : null
    property var activeTrack: snapshot ? snapshot.tracks.find(function(t) { return t.language === track }) : null
    property var subtitleTracks: [{code: "source", label: "Original — " + languageName(snapshot ? snapshot.project.source_language : "auto")}]
        .concat(snapshot ? snapshot.tracks.map(function(t) { return {code: t.language, label: languageName(t.language)} }) : [])

    property var filteredHistory: {
        var list = appState.history || []
        if (libraryFilter === "all") return list
        if (libraryFilter === "ready") return list.filter(function(p) { return p.status === "ready" || p.status === "transcribed" })
        return list.filter(function(p) { return p.status !== "ready" && p.status !== "transcribed" })
    }

    property bool hasAnyConfidence: {
        for (var i = 0; i < cues.length; i++) {
            if (hasConfidence(cues[i])) return true
        }
        return false
    }

    property int lowConfidenceCount: {
        var n = 0
        for (var i = 0; i < cues.length; i++) {
            if (isLowConfidence(cues[i])) n++
        }
        return n
    }

    property int warningCount: {
        var n = 0
        for (var i = 0; i < cues.length; i++) {
            if (hasFormatWarnings(cues[i])) n++
        }
        return n
    }

    property var filteredCues: {
        var q = cueSearch.trim().toLowerCase()
        var out = []
        for (var i = 0; i < cues.length; i++) {
            var c = cues[i]
            if (onlyLowConfidence && !isLowConfidence(c)) continue
            if (onlyWarnings && !hasFormatWarnings(c)) continue
            if (!q) {
                out.push({cue: c, origIndex: i})
                continue
            }
            var t = track === "source" ? "" : translated(c.id)
            var sp = speakerNames(c.speaker_ids)
            if ((c.source_text && c.source_text.toLowerCase().indexOf(q) >= 0)
                || (t && t.toLowerCase().indexOf(q) >= 0)
                || (sp && sp.toLowerCase().indexOf(q) >= 0)) {
                out.push({cue: c, origIndex: i})
            }
        }
        return out
    }

    function hasConfidence(cue) {
        return !!cue && typeof cue.confidence === "number" && !isNaN(cue.confidence)
    }
    function isLowConfidence(cue) {
        return hasConfidence(cue) && cue.confidence < lowConfidenceThreshold
    }
    function formatConfidence(cue) {
        return hasConfidence(cue) ? Math.round(cue.confidence * 100) + "%" : ""
    }
    function formatWarnings(cue) {
        if (!cue || !cue.warnings || !cue.warnings.length) return []
        return cue.warnings.filter(function(w) { return w !== "Review recognition" })
    }
    function hasFormatWarnings(cue) {
        return formatWarnings(cue).length > 0
    }
    function shortWarningLabel(cue) {
        var ws = formatWarnings(cue)
        if (!ws.length) return ""
        var first = ws[0]
        var shortName = first === "Fast reading speed" ? "Fast"
            : first === "Long subtitle line" ? "Long line"
            : first === "More than two lines" ? ">2 lines"
            : first === "Long cue" ? "Long cue"
            : first
        return ws.length > 1 ? ("⚠ " + shortName + " +" + (ws.length - 1)) : ("⚠ " + shortName)
    }
    function speakerNames(ids) {
        return (ids || []).map(function(id) {
            var s = speakers.find(function(s) { return s.id === id })
            return s ? s.label : id
        }).join(", ")
    }
    function speakerColor(ids) {
        if (!ids || !ids.length) return ""
        for (var i = 0; i < ids.length; i++) {
            var s = speakers.find(function(sp) { return sp.id === ids[i] })
            if (s && s.color) return s.color
        }
        return ""
    }
    function languageName(code) {
        if (!code) return ""
        var lower = code.toLowerCase()
        if (lower === "auto") return "Auto-detect (auto)"
        for (var i = 0; i < languageCatalog.length; i++) {
            if (languageCatalog[i].code === lower) {
                return languageCatalog[i].name + " (" + lower + ")"
            }
        }
        return code.toUpperCase() + " (" + lower + ")"
    }
    function spokenLanguageOptions() {
        var out = [{code: "auto", label: "Auto-detect (auto)"}]
        for (var i = 0; i < languageCatalog.length; i++) {
            var item = languageCatalog[i]
            out.push({code: item.code, label: item.name + " (" + item.code + ")"})
        }
        return out
    }
    function availableTranslationLanguages() {
        var models = appState.models || []
        var tm = models.find(function(m) { return m.id === selectedTranslationId })
            || models.find(function(m) { return m.family === "nllb" || m.family === "m2m100" || m.family === "madlad" })
        var supported = tm && tm.languages && tm.languages.length > 0 ? tm.languages : null
        var seen = {}
        var out = []
        for (var i = 0; i < languageCatalog.length; i++) {
            var item = languageCatalog[i]
            if (!supported || supported.indexOf(item.code) >= 0) {
                out.push({code: item.code, label: item.name + " (" + item.code + ")"})
                seen[item.code] = true
            }
        }
        if (supported) {
            var extras = []
            for (var j = 0; j < supported.length; j++) {
                var c = supported[j]
                if (c && c !== "multilingual" && !seen[c]) extras.push(c)
            }
            extras.sort()
            for (var k = 0; k < extras.length; k++) {
                out.push({code: extras[k], label: languageName(extras[k])})
            }
        }
        return out
    }
    function suggestedExportFilename() {
        if (!snapshot || !snapshot.project) return "subtitles.srt"
        var rawTitle = (snapshot.project.title || "subtitles").trim()
        var safeTitle = rawTitle.replace(/[\/\\:*?"<>|]/g, " ").replace(/\s+/g, " ").trim()
        if (!safeTitle) safeTitle = "subtitles"
        var src = (snapshot.project.source_language || "").trim().toLowerCase()
        var isBilingual = bilingual.checked && exportLanguage !== "source"
        var ext = isBilingual ? "ass" : (exportFormat === "ass" ? "ass" : (exportFormat === "vtt" ? "vtt" : "srt"))
        var langTag = ""
        if (exportLanguage === "source") {
            langTag = (src && src !== "auto") ? src : "original"
        } else if (isBilingual) {
            langTag = (src && src !== "auto" && src !== exportLanguage)
                ? (src + "-" + exportLanguage)
                : ("bilingual-" + exportLanguage)
        } else {
            langTag = exportLanguage
        }
        return safeTitle + "." + langTag + "." + ext
    }
    function suggestedExportUrl() {
        var folder = appState.output_folder_url || ""
        if (!folder) return ""
        if (!folder.endsWith("/")) folder += "/"
        return folder + encodeURIComponent(suggestedExportFilename())
    }
    function suggestedMuxFilename() {
        if (!snapshot || !snapshot.project) return "video.subbed.mkv"
        var rawTitle = (snapshot.project.title || "video").trim()
        var safeTitle = rawTitle.replace(/[\/\\:*?"<>|]/g, " ").replace(/\s+/g, " ").trim()
        if (!safeTitle) safeTitle = "video"
        var src = (snapshot.project.source_language || "").trim().toLowerCase()
        var isBilingual = bilingual.checked && exportLanguage !== "source"
        var langTag = exportLanguage === "source"
            ? ((src && src !== "auto") ? src : "original")
            : (isBilingual ? ("bilingual-" + exportLanguage) : exportLanguage)
        return safeTitle + ".subbed." + langTag + ".mkv"
    }
    function suggestedMuxUrl() {
        var folder = appState.output_folder_url || ""
        if (!folder) return ""
        if (!folder.endsWith("/")) folder += "/"
        return folder + encodeURIComponent(suggestedMuxFilename())
    }
    function openBatchQueueDialog() {
        var list = appState.history || []
        var existing = {}
        for (var i = 0; i < list.length; i++) existing[list[i].id] = true
        var kept = selectedBatchIds.filter(function(id) { return !!existing[id] })
        if (kept.length === 0) {
            kept = list.filter(function(p) { return p.status !== "ready" }).map(function(p) { return p.id })
        }
        selectedBatchIds = kept
        batchQueueDialog.open()
    }
    function toggleBatchId(pid) {
        var idx = selectedBatchIds.indexOf(pid)
        var next = selectedBatchIds.slice()
        if (idx >= 0) next.splice(idx, 1)
        else next.push(pid)
        selectedBatchIds = next
    }
    function exportProblem() {
        if (exportLanguage === "source") return ""
        var t = snapshot ? snapshot.tracks.find(function(t) { return t.language === exportLanguage }) : null
        if (!t || cues.some(function(c) { return !t.cues.some(function(tc) { return tc.cue_id === c.id }) }))
            return "This translation is incomplete. Choose Process to generate missing subtitles."
        if (t.cues.some(function(c) { return c.stale }))
            return "This translation needs review. Confirm its edited cues or choose Process to regenerate."
        return ""
    }
    function processingOptions(range) {
        return {
            asr_model: selectedAsrId,
            translation_model: selectedTranslationId,
            asr_device: asrDevice.currentText,
            translation_device: translationDevice.currentText,
            threads: threads.value,
            range: range || null,
            diarize: detectSpeakers.checked
        }
    }
    function send(value) { backend.dispatch(JSON.stringify(value)) }
    function stamp(ms) {
        var total = Math.max(0, Math.floor(ms / 1000))
        var h = Math.floor(total / 3600)
        var m = Math.floor((total % 3600) / 60)
        var s = total % 60
        return h > 0
            ? h + ":" + m.toString().padStart(2, "0") + ":" + s.toString().padStart(2, "0")
            : m + ":" + s.toString().padStart(2, "0")
    }
    function translated(id) {
        var t = activeTrack ? activeTrack.cues.find(function(c) { return c.cue_id === id }) : null
        return t ? t.text : ""
    }
    function openProject(projectId) {
        if (dirty) saveCue()
        selected = -1
        cueSearch = ""
        onlyLowConfidence = false
        onlyWarnings = false
        activePage = "editor"
        send({action: "open", project: projectId})
    }
    function seekTo(ms) {
        var clamped = Math.max(0, Math.min(Math.round(ms), player.duration > 0 ? player.duration : Math.round(ms)))
        if (player.playbackState === MediaPlayer.StoppedState) {
            player.pause()
        }
        player.position = clamped
    }
    function selectCue(index) {
        if (dirty) saveCue()
        selected = index
        loadEditor()
        if (currentCue) seekTo(currentCue.start_ms)
    }
    function setFieldText(field, nextText) {
        if (field.text === nextText) return
        var pos = field.cursorPosition
        field.text = nextText
        if (field.activeFocus) {
            field.cursorPosition = Math.min(pos, nextText.length)
        }
    }
    function loadEditor() {
        editorLoading = true
        editedSpeakerIds = currentCue && currentCue.speaker_ids ? currentCue.speaker_ids.slice() : []
        speakerAssignmentChanged = false
        setFieldText(sourceEdit, currentCue ? currentCue.source_text : "")
        setFieldText(translationEdit, currentCue ? translated(currentCue.id) : "")
        setFieldText(startEdit, currentCue ? currentCue.start_ms.toString() : "0")
        setFieldText(endEdit, currentCue ? currentCue.end_ms.toString() : "0")
        setFieldText(languageEdit, currentCue && currentCue.source_language ? currentCue.source_language : "")
        editorLoading = false
        dirty = false
    }
    function saveCue(forceTranslation) {
        if (!currentCue || !dirty || appState.busy) return
        var c = JSON.parse(JSON.stringify(currentCue))
        c.source_text = sourceEdit.text
        c.start_ms = Number(startEdit.text)
        c.end_ms = Number(endEdit.text)
        c.source_language = languageEdit.text.trim() || null
        c.speaker_ids = editedSpeakerIds.slice()
        if (speakerAssignmentChanged) c.speakers_edited = true
        var updatedTranslation = track !== "source" && (forceTranslation || translationEdit.text !== translated(currentCue.id))
            ? translationEdit.text : null
        send({action: "edit", project: snapshot.project.id, cue: c, language: track, translation: updatedTranslation})
        dirty = false
    }
    function refreshOverlay() {
        var cue = cues.find(function(c) { return player.position >= c.start_ms && player.position < c.end_ms })
        activeCueId = cue ? cue.id : ""
        if (!cue) { overlay = ""; overlayColor = "white"; return }
        var source = (currentCue && cue.id === currentCue.id && dirty) ? sourceEdit.text : cue.source_text
        var target = (currentCue && cue.id === currentCue.id && dirty) ? translationEdit.text : translated(cue.id)
        var cueSpeakers = (currentCue && cue.id === currentCue.id && dirty) ? editedSpeakerIds : cue.speaker_ids
        var spCol = speakerColor(cueSpeakers)
        overlayColor = spCol ? spCol : "white"
        overlay = !showSubtitles.checked ? ""
            : track === "source" ? source
            : (previewBilingual.checked ? source.replace(/\n/g, " ") + "\n" + target.replace(/\n/g, " ") : target)
        if (overlay && previewSpeakers.checked) {
            var names = speakerNames(cueSpeakers)
            if (names) overlay = names + ": " + overlay
        }
    }
    function isRtlLanguage(code) {
        if (!code) return false
        var c = code.toLowerCase()
        return c === "he" || c === "iw" || c === "ar" || c === "fa" || c === "ur" || c === "yi"
    }
    function formatBytes(bytes) {
        if (!bytes || bytes <= 0) return "0 MB"
        if (bytes >= 1e9) return (bytes / 1e9).toFixed(2) + " GB"
        if (bytes >= 1e6) return (bytes / 1e6).toFixed(0) + " MB"
        return Math.max(1, Math.round(bytes / 1e3)) + " KB"
    }
    function escapeHtml(s) {
        return (s || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    }
    function escapeRegex(s) {
        return (s || "").replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
    }
    function highlightedSourceHtml(cue) {
        if (!cue) return ""
        var text = cue.source_text || ""
        var words = cue.low_confidence_words || []
        if (!words.length) return escapeHtml(text).replace(/\n/g, "<br/>")
        var escapedWords = words
            .filter(function(w) { return w && w.length > 0 })
            .map(function(w) { return escapeRegex(w) })
        if (!escapedWords.length) return escapeHtml(text).replace(/\n/g, "<br/>")
        var rx = new RegExp("(" + escapedWords.join("|") + ")", "gi")
        var parts = text.split(rx)
        var out = ""
        for (var i = 0; i < parts.length; i++) {
            var seg = escapeHtml(parts[i])
            if (i % 2 === 1) {
                out += "<u><font color=\"#C2410C\"><b>" + seg + "</b></font></u>"
            } else {
                out += seg
            }
        }
        return out.replace(/\n/g, "<br/>")
    }
    function isTyping() {
        var f = window.activeFocusItem
        if (!f) return false
        var name = f.toString()
        return name.indexOf("TextInput") >= 0
            || name.indexOf("TextEdit") >= 0
            || name.indexOf("TextField") >= 0
            || name.indexOf("TextArea") >= 0
            || name.indexOf("SpinBox") >= 0
    }
    function selectStepCue(delta) {
        if (!cues.length) return
        var next = selected < 0 ? 0 : Math.max(0, Math.min(cues.length - 1, selected + delta))
        selectCue(next)
    }
    function jumpToNextLowConfidence() {
        if (!cues.length || lowConfidenceCount === 0) return
        var start = selected >= 0 ? (selected + 1) % cues.length : 0
        for (var off = 0; off < cues.length; off++) {
            var idx = (start + off) % cues.length
            if (isLowConfidence(cues[idx])) {
                selectCue(idx)
                return
            }
        }
    }
    function splitCurrentCue() {
        if (!snapshot || !currentCue || appState.busy) return
        if (dirty) saveCue()
        var pivot = (player.position >= currentCue.start_ms + 100 && player.position <= currentCue.end_ms - 100)
            ? Math.round(player.position)
            : null
        send({
            action: "split_cue",
            project: snapshot.project.id,
            cue_id: currentCue.id,
            split_ms: pivot
        })
    }
    function mergeCurrentCue() {
        if (!snapshot || !currentCue || selected < 0 || selected + 1 >= cues.length || appState.busy) return
        if (dirty) saveCue()
        send({
            action: "merge_cues",
            project: snapshot.project.id,
            cue_id: currentCue.id
        })
    }
    function insertCueAtPlayhead() {
        if (!snapshot || appState.busy) return
        if (dirty) saveCue()
        var pos = Math.max(0, Math.round(player.position))
        var dur = snapshot.project.duration_ms || 60000
        var start = Math.min(pos, Math.max(0, dur - 1500))
        var end = Math.min(dur, start + 2000)
        send({
            action: "insert_cue",
            project: snapshot.project.id,
            start_ms: start,
            end_ms: end,
            text: "New subtitle"
        })
    }
    function deleteCurrentCue() {
        if (!snapshot || !currentCue || appState.busy) return
        dirty = false
        autosave.stop()
        send({
            action: "delete_cue",
            project: snapshot.project.id,
            cue_id: currentCue.id
        })
    }
    function openImportSubtitlesDialog() {
        if (!snapshot || appState.busy) return
        if (dirty) saveCue()
        send({action: "probe_subtitles", project: snapshot.project.id})
        importSubsDialog.open()
    }
    function confirmRemoveProject(projectId, projectTitle) {
        if (!projectId || appState.busy) return
        pendingRemoveProjectId = projectId
        pendingRemoveProjectTitle = projectTitle || ""
        removeDialog.open()
    }
    function selectWordInSource(word) {
        if (!word) return
        var idx = sourceEdit.text.toLowerCase().indexOf(word.toLowerCase())
        if (idx >= 0) {
            sourceEdit.forceActiveFocus()
            sourceEdit.select(idx, idx + word.length)
        }
    }
    function hasAnyAsrModel() {
        var list = appState.models || []
        return list.some(function(m) { return m.family === "whisper" || m.family === "nemotron" })
    }
    function process(range) {
        startedAt = Date.now()
        stageStartedAt = startedAt
        elapsedSeconds = 0
        previousStage = ""
        send({action: "process", project: snapshot.project.id, options: processingOptions(range)})
    }
    function changed() {
        if (!editorLoading) {
            dirty = true
            autosave.restart()
            refreshOverlay()
        }
    }

    onSnapshotChanged: Qt.callLater(function() {
        if (!snapshot) {
            activePage = "library"
            return
        }
        if (!subtitleTracks.some(function(t) { return t.code === track })) track = "source"
        if (!subtitleTracks.some(function(t) { return t.code === exportLanguage })) exportLanguage = "source"
        if (appState.select_cue_id && appState.select_cue_id !== lastHandledSelectCueId) {
            lastHandledSelectCueId = appState.select_cue_id
            var found = cues.findIndex(function(c) { return c.id === appState.select_cue_id })
            if (found >= 0) selected = found
        }
        if (selected >= cues.length) selected = cues.length - 1
        if (!dirty) loadEditor()
        refreshOverlay()
        if (wave.visible) wave.requestPaint()
    })
    onTrackChanged: Qt.callLater(function() { loadEditor(); refreshOverlay() })
    Component.onCompleted: Qt.callLater(function() {
        if (!appState.onboarding_dismissed && !hasAnyAsrModel()) {
            onboardingDialog.open()
        }
    })

    // ─── Editor Keyboard Shortcuts ────────────────────────────────────────────
    Shortcut {
        sequence: "Space"
        enabled: activePage === "editor" && !!snapshot && !isTyping()
        onActivated: player.playbackState === MediaPlayer.PlayingState ? player.pause() : player.play()
    }
    Shortcut {
        sequence: "Left"
        enabled: activePage === "editor" && !!snapshot && !isTyping()
        onActivated: seekTo(player.position - 2000)
    }
    Shortcut {
        sequence: "Right"
        enabled: activePage === "editor" && !!snapshot && !isTyping()
        onActivated: seekTo(player.position + 2000)
    }
    Shortcut {
        sequence: "Ctrl+Up"
        enabled: activePage === "editor" && !!snapshot && cues.length > 0
        onActivated: selectStepCue(-1)
    }
    Shortcut {
        sequence: "Ctrl+Down"
        enabled: activePage === "editor" && !!snapshot && cues.length > 0
        onActivated: selectStepCue(1)
    }
    onClosing: function(close) {
        player.stop()
        player.source = ""
        if (dirty || appState.busy) {
            close.accepted = false
            closeAfterSave = true
            if (appState.busy) send({action: "cancel"})
            else saveCue()
        }
    }

    Timer {
        interval: 100
        running: true
        repeat: true
        onTriggered: {
            backend.poll()
            window.refreshOverlay()
            if (wave.visible) wave.requestPaint()
            if (closeAfterSave && !appState.busy) {
                if (appState.error !== "") closeAfterSave = false
                else if (!dirty) {
                    player.stop()
                    player.source = ""
                    Qt.quit()
                }
            }
        }
    }
    Timer { id: autosave; interval: 1200; onTriggered: window.saveCue() }
    Timer {
        interval: 1000
        running: appState.busy
        repeat: true
        onTriggered: {
            elapsedSeconds = (Date.now() - startedAt) / 1000
            if (previousStage !== appState.stage) {
                previousStage = appState.stage
                stageStartedAt = Date.now()
            }
        }
    }

    // ─── File Dialogs ─────────────────────────────────────────────────────────
    FileDialog {
        id: videoDialog
        title: "Open a video"
        nameFilters: ["Video files (*.mp4 *.mov *.mkv *.webm *.avi)", "All files (*)"]
        onAccepted: send({action: "probe", path: selectedFile.toString()})
    }
    FileDialog {
        id: relinkDialog
        title: "Relink source video"
        onAccepted: send({action: "relink", project: snapshot.project.id, path: selectedFile.toString()})
    }
    FileDialog {
        id: exportDialog
        title: "Export " + (exportLanguage === "source" ? "original" : languageName(exportLanguage)) + " subtitles"
        fileMode: FileDialog.SaveFile
        nameFilters: bilingual.checked && exportLanguage !== "source"
            ? ["Advanced SubStation Alpha (*.ass)"]
            : (exportFormat === "ass"
                ? ["Advanced SubStation Alpha (*.ass)", "SubRip (*.srt)", "WebVTT (*.vtt)"]
                : (exportFormat === "vtt"
                    ? ["WebVTT (*.vtt)", "SubRip (*.srt)", "Advanced SubStation Alpha (*.ass)"]
                    : ["SubRip (*.srt)", "WebVTT (*.vtt)", "Advanced SubStation Alpha (*.ass)"]))
        onAccepted: send({
            action: "export",
            project: snapshot.project.id,
            path: selectedFile.toString(),
            language: exportLanguage,
            style: {
                font: fontEdit.text,
                font_size: fontSize.value,
                alignment: placement.currentIndex === 0 ? 2 : 8,
                bilingual: bilingual.checked && exportLanguage !== "source",
                rtl_fix: rtlFixCheck.checked
            }
        })
    }
    FileDialog {
        id: muxDialog
        title: "Mux soft subtitles into video"
        fileMode: FileDialog.SaveFile
        nameFilters: ["Matroska Video (*.mkv)", "MP4 Video (*.mp4)"]
        onAccepted: {
            if (!snapshot) return
            var effLang = exportLanguage === "source" ? snapshot.project.source_language : exportLanguage
            send({
                action: "mux_video",
                project: snapshot.project.id,
                path: selectedFile.toString(),
                language: exportLanguage,
                format: exportFormat,
                title: languageName(effLang),
                style: {
                    font: fontEdit.text,
                    font_size: fontSize.value,
                    alignment: placement.currentIndex === 0 ? 2 : 8,
                    bilingual: bilingual.checked && exportLanguage !== "source",
                    rtl_fix: rtlFixCheck.checked
                }
            })
        }
    }
    FileDialog {
        id: batchVideoDialog
        title: "Add videos to library"
        fileMode: FileDialog.OpenFiles
        nameFilters: ["Video files (*.mp4 *.mov *.mkv *.webm *.avi)", "All files (*)"]
        onAccepted: {
            var urls = []
            for (var i = 0; i < selectedFiles.length; i++) {
                urls.push(selectedFiles[i].toString())
            }
            if (urls.length === 1) {
                send({action: "probe", path: urls[0]})
            } else if (urls.length > 1) {
                pendingBatchImportUrls = urls
                batchImportDialog.open()
            }
        }
    }
    FileDialog {
        id: subtitlesFileDialog
        title: "Import subtitle file (.srt, .vtt, or .ass)"
        nameFilters: ["Subtitle files (*.srt *.vtt *.ass)", "All files (*)"]
        onAccepted: {
            if (!snapshot) return
            send({
                action: "import_subtitles_file",
                project: snapshot.project.id,
                path: selectedFile.toString(),
                language: importSubTarget === "source" ? "source" : importSubLang
            })
        }
    }
    FileDialog {
        id: backupDialog
        title: "Save database backup"
        fileMode: FileDialog.SaveFile
        nameFilters: ["SQLite database (*.sqlite3)"]
        onAccepted: send({action: "backup", path: selectedFile.toString()})
    }
    FileDialog {
        id: manifestDialog
        title: "Open model manifest"
        nameFilters: ["Model manifest (*.json)"]
        onAccepted: send({action: "model_manifest", path: selectedFile.toString()})
    }
    ColorDialog {
        id: speakerColorDialog
        title: "Choose Speaker Subtitle Color"
        onAccepted: {
            if (!snapshot || !colorPickerSpeakerId) return
            var hex = selectedColor.toString().toUpperCase()
            // Qt ColorDialog returns #RRGGBB or #AARRGGBB; keep #RRGGBB
            if (hex.length === 9 && hex.startsWith("#")) {
                hex = "#" + hex.slice(3)
            }
            send({
                action: "set_speaker_color",
                project: snapshot.project.id,
                speaker: colorPickerSpeakerId,
                color: hex
            })
        }
    }

    // ─── Modern Top Header Bar ────────────────────────────────────────────────
    header: Rectangle {
        height: 62
        color: window.bgHeader
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            spacing: 14

            // Brand Mark
            RowLayout {
                spacing: 10
                Rectangle {
                    width: 34
                    height: 34
                    radius: 9
                    color: window.accent
                    Text {
                        anchors.centerIn: parent
                        text: "S/"
                        color: "#FFFFFF"
                        font.family: window.uiFont
                        font.pixelSize: 15
                        font.bold: true
                    }
                }
                Column {
                    spacing: 1
                    Text {
                        text: "SubsGen"
                        font.family: window.uiFont
                        font.pixelSize: 16
                        font.weight: Font.Bold
                        color: window.inkPrimary
                    }
                    Text {
                        text: "LOCAL SUBTITLE STUDIO"
                        font.family: window.uiFont
                        font.pixelSize: 9
                        font.weight: Font.DemiBold
                        font.letterSpacing: 0.9
                        color: window.inkMuted
                    }
                }
            }

            // Segmented Page Tabs
            Rectangle {
                Layout.leftMargin: 18
                implicitHeight: 36
                implicitWidth: tabRow.implicitWidth + 8
                radius: 10
                color: window.bgSubtle
                RowLayout {
                    id: tabRow
                    anchors.centerIn: parent
                    spacing: 4
                    Button {
                        id: libTab
                        implicitHeight: 28
                        leftPadding: 12
                        rightPadding: 12
                        text: "Library  " + (appState.history ? appState.history.length : 0)
                        onClicked: {
                            if (dirty) saveCue()
                            if (player.playbackState === MediaPlayer.PlayingState) player.pause()
                            activePage = "library"
                        }
                        contentItem: Text {
                            text: libTab.text
                            font.family: window.uiFont
                            font.pixelSize: 13
                            font.weight: activePage === "library" ? Font.DemiBold : Font.Medium
                            color: activePage === "library" ? window.accentInk : window.inkSecondary
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 7
                            color: activePage === "library" ? window.bgCard : "transparent"
                            border.color: activePage === "library" ? window.borderSubtle : "transparent"
                            border.width: 1
                        }
                    }
                    Button {
                        id: edTab
                        implicitHeight: 28
                        leftPadding: 12
                        rightPadding: 12
                        enabled: !!snapshot
                        text: "Editor"
                        onClicked: activePage = "editor"
                        contentItem: Text {
                            text: edTab.text
                            font.family: window.uiFont
                            font.pixelSize: 13
                            font.weight: activePage === "editor" ? Font.DemiBold : Font.Medium
                            color: !edTab.enabled ? window.inkMuted
                                : activePage === "editor" ? window.accentInk
                                : window.inkSecondary
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 7
                            color: activePage === "editor" ? window.bgCard : "transparent"
                            border.color: activePage === "editor" ? window.borderSubtle : "transparent"
                            border.width: 1
                        }
                    }
                }
            }

            Item { Layout.fillWidth: true }

            // Local privacy badge
            Rectangle {
                implicitHeight: 26
                implicitWidth: localRow.implicitWidth + 16
                radius: 13
                color: window.accentSoft
                Row {
                    id: localRow
                    anchors.centerIn: parent
                    spacing: 6
                    Rectangle { width: 7; height: 7; radius: 4; color: window.accent; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "100% Local"; font.family: window.uiFont; font.pixelSize: 11; font.weight: Font.DemiBold; color: window.accentInk }
                }
            }

            SecondaryButton { text: "Models"; onClicked: modelsDialog.open() }
            SecondaryButton { text: "Settings"; onClicked: settingsDialog.open() }
            PrimaryButton { text: "+ Open Video"; enabled: !appState.busy; onClicked: videoDialog.open() }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: window.borderSubtle
        }
    }

    // ─── Main Workspace Container ─────────────────────────────────────────────
    Item {
        anchors.fill: parent

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            // Global Error Callout Banner
            Rectangle {
                visible: appState.error !== ""
                Layout.fillWidth: true
                Layout.margins: 16
                Layout.bottomMargin: 0
                implicitHeight: errRow.implicitHeight + 20
                radius: 10
                color: window.dangerBg
                border.color: window.dangerBorder
                border.width: 1
                RowLayout {
                    id: errRow
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 10
                    Text {
                        text: appState.error
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: window.danger
                        font.family: window.uiFont
                        font.pixelSize: 13
                    }
                }
            }

            // ══════════════════════════════════════════════════════════════════
            // PAGE 1: DEDICATED FULL-PAGE LIBRARY
            // ══════════════════════════════════════════════════════════════════
            Item {
                visible: activePage === "library"
                Layout.fillWidth: true
                Layout.fillHeight: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 24
                    spacing: 18

                    // Library Hero & Search / Filter Toolbar
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 14
                        Column {
                            spacing: 2
                            Text {
                                text: "Video Library"
                                font.family: window.uiFont
                                font.pixelSize: 24
                                font.weight: Font.Bold
                                color: window.inkPrimary
                            }
                            Text {
                                text: "Import MP4, MOV, or MKV videos. Everything stays private on your Mac."
                                font.family: window.uiFont
                                font.pixelSize: 13
                                color: window.inkSecondary
                            }
                        }
                        Item { Layout.fillWidth: true }

                        // Filter Chips
                        RowLayout {
                            spacing: 6
                            Repeater {
                                model: [
                                    {id: "all", label: "All"},
                                    {id: "ready", label: "Ready"},
                                    {id: "imported", label: "Needs Processing"}
                                ]
                                delegate: Button {
                                    required property var modelData
                                    id: fChip
                                    implicitHeight: 32
                                    leftPadding: 12
                                    rightPadding: 12
                                    text: modelData.label
                                    onClicked: libraryFilter = modelData.id
                                    contentItem: Text {
                                        text: fChip.text
                                        font.family: window.uiFont
                                        font.pixelSize: 12
                                        font.weight: libraryFilter === modelData.id ? Font.DemiBold : Font.Medium
                                        color: libraryFilter === modelData.id ? window.accentInk : window.inkSecondary
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                    background: Rectangle {
                                        radius: 16
                                        color: libraryFilter === modelData.id ? window.accentSoft : window.bgCard
                                        border.color: libraryFilter === modelData.id ? "#9FD0B4" : window.borderSubtle
                                        border.width: 1
                                    }
                                }
                            }
                        }

                        SecondaryButton {
                            text: "Batch Queue…"
                            enabled: !appState.busy
                            onClicked: openBatchQueueDialog()
                        }

                        StyledField {
                            id: librarySearch
                            Layout.preferredWidth: 240
                            placeholderText: "Search library…"
                            onTextEdited: searchDelay.restart()
                            Timer {
                                id: searchDelay
                                interval: 300
                                onTriggered: if (!appState.busy) send({action: "history", search: librarySearch.text})
                            }
                        }
                    }

                    // Empty / First-Use State
                    Rectangle {
                        visible: filteredHistory.length === 0
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 16
                        color: window.bgCard
                        border.color: window.borderSubtle
                        border.width: 1
                        Column {
                            anchors.centerIn: parent
                            spacing: 14
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 64; height: 64; radius: 18
                                color: window.accentSoft
                                Text { anchors.centerIn: parent; text: "▶"; font.pixelSize: 26; color: window.accent }
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: (appState.history && appState.history.length > 0)
                                    ? "No projects match this filter"
                                    : "Create accurate local subtitles"
                                font.family: window.uiFont
                                font.pixelSize: 22
                                font.weight: Font.Bold
                                color: window.inkPrimary
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: "Drop a video file anywhere in this window, or click Open Video to begin."
                                font.family: window.uiFont
                                font.pixelSize: 13
                                color: window.inkSecondary
                            }
                            PrimaryButton {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: "+ Open Video"
                                enabled: !appState.busy
                                onClicked: videoDialog.open()
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: "MP4 · MOV · MKV · Hardware-accelerated on Apple Silicon"
                                font.family: window.uiFont
                                font.pixelSize: 11
                                color: window.inkMuted
                            }
                        }
                    }

                    // Responsive Project Card Grid
                    GridView {
                        id: libraryGrid
                        visible: filteredHistory.length > 0
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        property int columns: Math.max(2, Math.floor(width / 300))
                        cellWidth: Math.floor(width / columns)
                        cellHeight: 262
                        model: filteredHistory
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                        delegate: Item {
                            required property var modelData
                            width: libraryGrid.cellWidth
                            height: libraryGrid.cellHeight
                            property bool isCurrent: !!snapshot && snapshot.project.id === modelData.id

                            Rectangle {
                                id: card
                                anchors.fill: parent
                                anchors.margins: 8
                                radius: 14
                                color: window.bgCard
                                border.color: isCurrent ? window.accent
                                    : cardMouse.containsMouse ? window.borderStrong
                                    : window.borderSubtle
                                border.width: isCurrent ? 2 : 1
                                Behavior on border.color { ColorAnimation { duration: 120 } }

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 0

                                    // 16:9 Thumbnail Stage
                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 146
                                        radius: 13
                                        color: "#16201B"
                                        clip: true
                                        // Flatten bottom corners
                                        Rectangle {
                                            anchors.bottom: parent.bottom
                                            width: parent.width
                                            height: 14
                                            color: parent.color
                                        }
                                        Image {
                                            anchors.fill: parent
                                            source: modelData.poster_url || ""
                                            fillMode: Image.PreserveAspectCrop
                                            asynchronous: true
                                            cache: false
                                        }
                                        // Subtle placeholder emblem if no thumbnail yet
                                        Text {
                                            anchors.centerIn: parent
                                            visible: !modelData.poster_url
                                            text: "▶"
                                            font.pixelSize: 28
                                            color: "#4E685B"
                                        }
                                        // Status badge top-left
                                        StatusPill {
                                            anchors.top: parent.top
                                            anchors.left: parent.left
                                            anchors.margins: 10
                                            statusText: modelData.status
                                        }
                                        // Duration pill bottom-right
                                        Rectangle {
                                            anchors.bottom: parent.bottom
                                            anchors.right: parent.right
                                            anchors.margins: 10
                                            height: 22
                                            width: durLbl.implicitWidth + 12
                                            radius: 6
                                            color: "#CC101814"
                                            Text {
                                                id: durLbl
                                                anchors.centerIn: parent
                                                text: stamp(modelData.duration_ms)
                                                font.family: "Menlo"
                                                font.pixelSize: 11
                                                color: "#FFFFFF"
                                            }
                                        }
                                    }

                                    // Card Body
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        Layout.margins: 12
                                        spacing: 6
                                        Text {
                                            text: modelData.title
                                            Layout.fillWidth: true
                                            font.family: window.uiFont
                                            font.pixelSize: 14
                                            font.weight: Font.DemiBold
                                            color: window.inkPrimary
                                            elide: Text.ElideRight
                                            maximumLineCount: 2
                                            wrapMode: Text.Wrap
                                        }
                                        Item { Layout.fillHeight: true }
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Rectangle {
                                                implicitHeight: 22
                                                implicitWidth: langLbl.implicitWidth + 14
                                                radius: 6
                                                color: window.bgSubtle
                                                Text {
                                                    id: langLbl
                                                    anchors.centerIn: parent
                                                    text: modelData.source_language.toUpperCase()
                                                        + (modelData.target_languages.length ? " → " + modelData.target_languages.join(", ").toUpperCase() : "")
                                                    font.family: window.uiFont
                                                    font.pixelSize: 11
                                                    font.weight: Font.Medium
                                                    color: window.inkSecondary
                                                }
                                            }
                                            Item { Layout.fillWidth: true }
                                            Text {
                                                text: modelData.updated_at.slice(0, 10)
                                                font.family: window.uiFont
                                                font.pixelSize: 11
                                                color: window.inkMuted
                                            }
                                        }
                                    }
                                }

                                MouseArea {
                                    id: cardMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: !appState.busy
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: openProject(modelData.id)
                                }

                                // Trash button (top-right over thumbnail, above cardMouse)
                                Rectangle {
                                    id: trashBtn
                                    anchors.top: parent.top
                                    anchors.right: parent.right
                                    anchors.margins: 10
                                    width: 30
                                    height: 30
                                    radius: 8
                                    color: trashMouse.containsMouse ? window.danger : "#B3101814"
                                    border.color: trashMouse.containsMouse ? window.danger : "#40FFFFFF"
                                    border.width: 1
                                    opacity: cardMouse.containsMouse || trashMouse.containsMouse ? 1.0 : 0.78
                                    Behavior on color { ColorAnimation { duration: 110 } }
                                    Behavior on opacity { NumberAnimation { duration: 110 } }

                                    // Crisp minimalist monochrome trash-can glyph
                                    Item {
                                        anchors.centerIn: parent
                                        width: 14
                                        height: 15
                                        // Handle
                                        Rectangle {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            y: 0
                                            width: 6
                                            height: 2
                                            radius: 1
                                            color: "#FFFFFF"
                                        }
                                        // Lid bar
                                        Rectangle {
                                            x: 0
                                            y: 2.5
                                            width: 14
                                            height: 1.5
                                            radius: 0.75
                                            color: "#FFFFFF"
                                        }
                                        // Can body
                                        Rectangle {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            y: 5
                                            width: 10
                                            height: 9.5
                                            radius: 1.5
                                            color: "transparent"
                                            border.color: "#FFFFFF"
                                            border.width: 1.5
                                            Rectangle {
                                                x: 2.75
                                                y: 2
                                                width: 1.25
                                                height: 5
                                                radius: 0.5
                                                color: "#FFFFFF"
                                            }
                                            Rectangle {
                                                x: 6
                                                y: 2
                                                width: 1.25
                                                height: 5
                                                radius: 0.5
                                                color: "#FFFFFF"
                                            }
                                        }
                                    }

                                    MouseArea {
                                        id: trashMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        enabled: !appState.busy
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: confirmRemoveProject(modelData.id, modelData.title)
                                    }
                                    ToolTip.visible: trashMouse.containsMouse
                                    ToolTip.delay: 350
                                    ToolTip.text: "Remove from library"
                                }
                            }
                        }
                    }
                }
            }

            // ══════════════════════════════════════════════════════════════════
            // PAGE 2: FULL-WIDTH STUDIO EDITOR
            // ══════════════════════════════════════════════════════════════════
            Item {
                visible: activePage === "editor" && !!snapshot
                Layout.fillWidth: true
                Layout.fillHeight: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 12

                    // Project Header & Primary Action Bar
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 54
                        radius: 12
                        color: window.bgCard
                        border.color: window.borderSubtle
                        border.width: 1
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 10

                            GhostButton {
                                text: "← Library"
                                onClicked: {
                                    if (dirty) saveCue()
                                    if (player.playbackState === MediaPlayer.PlayingState) player.pause()
                                    activePage = "library"
                                }
                            }
                            Rectangle { width: 1; height: 22; color: window.borderSubtle }
                            Text {
                                text: snapshot ? snapshot.project.title : ""
                                Layout.fillWidth: true
                                font.family: window.uiFont
                                font.pixelSize: 16
                                font.weight: Font.DemiBold
                                color: window.inkPrimary
                                elide: Text.ElideRight
                            }
                            StatusPill {
                                visible: !!snapshot
                                statusText: snapshot ? snapshot.project.status : ""
                            }
                            PrimaryButton {
                                text: "Process"
                                enabled: !!snapshot && !appState.busy && appState.media_state === "available"
                                onClicked: process(null)
                            }
                            SecondaryButton {
                                text: "Export…"
                                enabled: cues.length > 0 && !appState.busy
                                onClicked: exportSettings.open()
                            }
                            SecondaryButton {
                                id: moreBtn
                                text: "⋯"
                                implicitWidth: 36
                                leftPadding: 0
                                rightPadding: 0
                                enabled: !!snapshot && !appState.busy
                                onClicked: projectMenu.open()
                                StyledMenu {
                                    id: projectMenu
                                    x: moreBtn.width - width
                                    y: moreBtn.height + 6
                                    Action {
                                        text: "Import subtitles (.srt / .ass / MKV)…"
                                        onTriggered: openImportSubtitlesDialog()
                                    }
                                    Action {
                                        text: "Find & replace…"
                                        enabled: cues.length > 0
                                        onTriggered: findReplaceDialog.open()
                                    }
                                    Action {
                                        text: "Shift timings…"
                                        enabled: cues.length > 0
                                        onTriggered: shiftDialog.open()
                                    }
                                    MenuSeparator {
                                        padding: 4
                                        contentItem: Rectangle {
                                            implicitWidth: 210
                                            implicitHeight: 1
                                            color: window.borderSubtle
                                        }
                                    }
                                    Action {
                                        text: "Translation languages…"
                                        onTriggered: settingsDialog.open()
                                    }
                                    Action {
                                        text: "Re-transcribe full video…"
                                        enabled: cues.length > 0 && !dirty
                                        onTriggered: retranscribeDialog.open()
                                    }
                                    Action {
                                        text: "Relink source video…"
                                        onTriggered: relinkDialog.open()
                                    }
                                    Action {
                                        text: "Clear cache"
                                        onTriggered: send({action: "clear_cache", project: snapshot.project.id})
                                    }
                                    MenuSeparator {
                                        padding: 4
                                        contentItem: Rectangle {
                                            implicitWidth: 210
                                            implicitHeight: 1
                                            color: window.borderSubtle
                                        }
                                    }
                                    Action {
                                        text: "Delete project…"
                                        onTriggered: confirmRemoveProject(snapshot.project.id, snapshot.project.title)
                                    }
                                }
                            }
                        }
                    }

                    // Contextual Callouts (Missing Media / Pending Translations)
                    Rectangle {
                        visible: !!snapshot && appState.media_state !== "available"
                        Layout.fillWidth: true
                        implicitHeight: 44
                        radius: 10
                        color: window.warnBg
                        border.color: window.warnBorder
                        border.width: 1
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 10
                            Text {
                                text: "Source video is " + appState.media_state + ". Relink it to play or process."
                                Layout.fillWidth: true
                                color: window.warnInk
                                font.weight: Font.Medium
                            }
                            SecondaryButton { text: "Relink video…"; onClicked: relinkDialog.open() }
                        }
                    }

                    Rectangle {
                        visible: !!snapshot && snapshot.project.target_languages.some(function(code) {
                            return !snapshot.tracks.some(function(t) { return t.language === code })
                        })
                        Layout.fillWidth: true
                        implicitHeight: 40
                        radius: 10
                        color: window.warnBg
                        border.color: window.warnBorder
                        border.width: 1
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 10
                            Text {
                                text: "Some target translations (" + (snapshot ? snapshot.project.target_languages.join(", ") : "") + ") haven't been generated yet. Click Process to generate them."
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                color: window.warnInk
                                font.pixelSize: 12
                            }
                            GhostButton { text: "Languages…"; onClicked: settingsDialog.open() }
                        }
                    }

                    // ── Main Two-Column Studio Workspace ──────────────────────
                    SplitView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        orientation: Qt.Horizontal
                        handle: Item {
                            implicitWidth: 10
                            Rectangle {
                                anchors.centerIn: parent
                                width: 3
                                height: 36
                                radius: 2
                                color: window.borderStrong
                            }
                        }

                        // ── LEFT COLUMN: Video Stage + Transport + Waveform ───
                        ColumnLayout {
                            SplitView.fillWidth: true
                            SplitView.minimumWidth: 520
                            spacing: 10

                            // Preview Controls Card
                            Rectangle {
                                Layout.fillWidth: true
                                implicitHeight: 46
                                radius: 10
                                color: window.bgCard
                                border.color: window.borderSubtle
                                border.width: 1
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    spacing: 12
                                    Text {
                                        text: "Preview"
                                        font.weight: Font.DemiBold
                                        color: window.inkSecondary
                                    }
                                    Dropdown {
                                        id: trackPicker
                                        Layout.preferredWidth: 220
                                        model: subtitleTracks
                                        textRole: "label"
                                        valueRole: "code"
                                        currentIndex: Math.max(0, subtitleTracks.findIndex(function(t) { return t.code === track }))
                                        enabled: !appState.busy && !dirty
                                        Accessible.name: "Preview subtitle language"
                                        onActivated: track = currentValue
                                    }
                                    StyledCheckBox { id: showSubtitles; text: "Subtitles"; checked: true; onToggled: refreshOverlay() }
                                    StyledCheckBox { id: previewSpeakers; text: "Speakers"; checked: true; onToggled: refreshOverlay() }
                                    StyledCheckBox { id: previewBilingual; text: "Bilingual"; enabled: track !== "source"; onToggled: refreshOverlay() }
                                    Item { Layout.fillWidth: true }
                                }
                            }

                            // Dark Cinema Video Viewport
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Layout.minimumHeight: 280
                                color: window.cinemaBg
                                radius: 12
                                clip: true

                                MediaPlayer {
                                    id: player
                                    source: snapshot ? appState.media_url : ""
                                    videoOutput: video
                                    audioOutput: AudioOutput {
                                        id: playbackAudio
                                        volume: volumeSlider.value
                                        muted: muteButton.checked
                                        device: outputDevice.currentIndex > 0 && outputDevice.currentIndex <= playbackDevices.audioOutputs.length
                                            ? playbackDevices.audioOutputs[outputDevice.currentIndex - 1]
                                            : playbackDevices.defaultAudioOutput
                                    }
                                    onTracksChanged: if (audioTracks.length > 0 && activeAudioTrack < 0) activeAudioTrack = 0
                                    onSourceChanged: {
                                        playbackError.text = ""
                                        pendingPreviewPrime = source.toString().length > 0
                                    }
                                    onMediaStatusChanged: {
                                        if (pendingPreviewPrime && (mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia)) {
                                            pendingPreviewPrime = false
                                            if (playbackState === MediaPlayer.StoppedState) {
                                                // Prime decoder/renderer out of StoppedState so opening & scrubbed frames render immediately.
                                                player.pause()
                                            }
                                        }
                                    }
                                    onErrorOccurred: playbackError.text = "Playback failed: " + errorString + ". Check that this installation includes the Qt FFmpeg playback plugin."
                                }

                                VideoOutput {
                                    id: video
                                    anchors.fill: parent
                                    fillMode: VideoOutput.PreserveAspectFit
                                }

                                // Click video viewport to toggle Play / Pause
                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: player.playbackState === MediaPlayer.PlayingState ? player.pause() : player.play()
                                }

                                // Playback error pill
                                Rectangle {
                                    visible: playbackError.text !== ""
                                    anchors.top: parent.top
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    anchors.topMargin: 12
                                    width: Math.min(parent.width - 28, playbackError.implicitWidth + 24)
                                    height: playbackError.implicitHeight + 16
                                    radius: 8
                                    color: "#E0591A1A"
                                    Text {
                                        id: playbackError
                                        anchors.fill: parent
                                        anchors.margins: 8
                                        color: "#FFE2E2"
                                        wrapMode: Text.Wrap
                                        horizontalAlignment: Text.AlignHCenter
                                    }
                                }

                                // Subtitle Overlay
                                Text {
                                    x: video.contentRect.x + video.contentRect.width * 0.03
                                    y: placement.currentIndex === 0
                                        ? video.contentRect.y + video.contentRect.height - height - video.contentRect.height * 45 / 1080
                                        : video.contentRect.y + video.contentRect.height * 45 / 1080
                                    width: video.contentRect.width * 0.94
                                    horizontalAlignment: Text.AlignHCenter
                                    text: overlay
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.family: fontEdit.text
                                    font.pixelSize: Math.max(12, fontSize.value * video.contentRect.height / 1080)
                                    color: overlayColor
                                    style: Text.Outline
                                    styleColor: "black"
                                }
                            }

                            // Unified Transport & Audio Control Bar
                            Rectangle {
                                Layout.fillWidth: true
                                implicitHeight: 54
                                radius: 12
                                color: window.bgCard
                                border.color: window.borderSubtle
                                border.width: 1

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    spacing: 10

                                    PrimaryButton {
                                        implicitWidth: 38
                                        implicitHeight: 36
                                        leftPadding: 0
                                        rightPadding: 0
                                        text: player.playbackState === MediaPlayer.PlayingState ? "⏸" : "▶"
                                        Accessible.name: player.playbackState === MediaPlayer.PlayingState ? "Pause" : "Play"
                                        onClicked: player.playbackState === MediaPlayer.PlayingState ? player.pause() : player.play()
                                    }

                                    Text {
                                        text: stamp(timelineSlider.pressed ? timelineSlider.value : player.position) + " / " + stamp(player.duration)
                                        font.family: "Menlo"
                                        font.pixelSize: 12
                                        color: window.inkSecondary
                                        Layout.preferredWidth: 112
                                    }

                                    Timer {
                                        id: scrubTimer
                                        interval: 60
                                        onTriggered: {
                                            if (pendingSeekMs >= 0) {
                                                seekTo(pendingSeekMs)
                                                pendingSeekMs = -1
                                            }
                                        }
                                    }

                                    StyledSlider {
                                        id: timelineSlider
                                        Layout.fillWidth: true
                                        from: 0
                                        to: Math.max(1, player.duration)
                                        live: true
                                        onMoved: {
                                            pendingSeekMs = value
                                            if (!scrubTimer.running) scrubTimer.start()
                                        }
                                        onPressedChanged: {
                                            if (!pressed && pendingSeekMs >= 0) {
                                                scrubTimer.stop()
                                                seekTo(pendingSeekMs)
                                                pendingSeekMs = -1
                                            }
                                        }
                                    }
                                    Connections {
                                        target: player
                                        function onPositionChanged() {
                                            if (!timelineSlider.pressed) timelineSlider.value = player.position
                                        }
                                    }

                                    Dropdown {
                                        Layout.preferredWidth: 72
                                        model: ["0.5×", "0.75×", "1×", "1.25×", "1.5×", "2×"]
                                        currentIndex: 2
                                        onActivated: player.playbackRate = [0.5, 0.75, 1, 1.25, 1.5, 2][currentIndex]
                                    }

                                    Rectangle { width: 1; height: 22; color: window.borderSubtle }

                                    GhostButton {
                                        id: muteButton
                                        checkable: true
                                        implicitWidth: 34
                                        leftPadding: 0
                                        rightPadding: 0
                                        text: checked || volumeSlider.value === 0 ? "🔇" : "🔊"
                                        Accessible.name: "Mute audio"
                                    }

                                    StyledSlider {
                                        id: volumeSlider
                                        from: 0
                                        to: 1
                                        value: 1
                                        Layout.preferredWidth: 80
                                        Accessible.name: "Playback volume"
                                    }

                                    SecondaryButton {
                                        id: audioOptsBtn
                                        text: "Audio ▾"
                                        implicitHeight: 32
                                        onClicked: audioPopup.open()
                                        Popup {
                                            id: audioPopup
                                            x: audioOptsBtn.width - width
                                            y: -height - 8
                                            width: 300
                                            padding: 14
                                            background: Rectangle {
                                                radius: 12
                                                color: window.bgCard
                                                border.color: window.borderSubtle
                                                border.width: 1
                                            }
                                            ColumnLayout {
                                                width: parent.width
                                                spacing: 10
                                                Text { text: "Audio track"; font.weight: Font.DemiBold; color: window.inkSecondary }
                                                Dropdown {
                                                    Layout.fillWidth: true
                                                    model: player.audioTracks.map(function(t, i) { return "Audio track " + (i + 1) })
                                                    currentIndex: player.activeAudioTrack
                                                    onActivated: player.activeAudioTrack = currentIndex
                                                }
                                                Text { text: "Output device"; font.weight: Font.DemiBold; color: window.inkSecondary }
                                                Dropdown {
                                                    id: outputDevice
                                                    Layout.fillWidth: true
                                                    model: ["System audio output"].concat(playbackDevices.audioOutputs.map(function(d) { return d.description }))
                                                    Accessible.name: "Audio output device"
                                                }
                                                Text {
                                                    visible: playbackDevices.audioOutputs.length === 0
                                                    text: "No audio output detected"
                                                    color: window.warnInk
                                                    font.pixelSize: 11
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Interactive Waveform Timeline with Draggable Subtitle Cue Blocks
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 108
                                radius: 10
                                color: window.bgCard
                                border.color: window.borderSubtle
                                border.width: 1
                                clip: true

                                ColumnLayout {
                                    anchors.fill: parent
                                    anchors.margins: 6
                                    spacing: 4

                                    RowLayout {
                                        Layout.fillWidth: true
                                        Layout.leftMargin: 4
                                        Layout.rightMargin: 4
                                        spacing: 8
                                        Text {
                                            text: wave.isWindowMode
                                                ? ("Timeline · " + stamp(wave.viewStartMs) + " – " + stamp(wave.viewEndMs))
                                                : "Timeline · Full"
                                            font.family: "Menlo"
                                            font.pixelSize: 10
                                            font.weight: Font.Medium
                                            color: window.inkSecondary
                                        }
                                        Text {
                                            text: "Drag selected cue edges to retime · Space Play · ←/→ ±2s"
                                            font.pixelSize: 10
                                            color: window.inkMuted
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                        Button {
                                            id: waveZoomBtn
                                            implicitHeight: 20
                                            leftPadding: 8
                                            rightPadding: 8
                                            onClicked: {
                                                waveZoomed = !waveZoomed
                                                wave.requestPaint()
                                            }
                                            contentItem: Text {
                                                text: waveZoomed ? "Zoom: 30s" : "Zoom: Full"
                                                font.family: window.uiFont
                                                font.pixelSize: 10
                                                font.weight: Font.DemiBold
                                                color: window.accentInk
                                                horizontalAlignment: Text.AlignHCenter
                                                verticalAlignment: Text.AlignVCenter
                                            }
                                            background: Rectangle {
                                                radius: 10
                                                color: window.accentSoft
                                                border.color: "#B6DEC6"
                                                border.width: 1
                                            }
                                        }
                                    }

                                    Canvas {
                                        id: wave
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        property var peaks: appState.waveform
                                        property string dragMode: "" // "" | "seek" | "start" | "end"
                                        property real frozenCenterMs: 0
                                        property real totalMs: Math.max(1, player.duration > 0 ? player.duration : (snapshot ? snapshot.project.duration_ms : 1))
                                        property bool isWindowMode: waveZoomed && totalMs > 40000
                                        property real windowSpanMs: isWindowMode ? 30000 : totalMs
                                        property real centerMs: dragMode === "start" || dragMode === "end"
                                            ? frozenCenterMs
                                            : player.position
                                        property real viewStartMs: isWindowMode
                                            ? Math.max(0, Math.min(totalMs - windowSpanMs, centerMs - windowSpanMs / 2))
                                            : 0
                                        property real viewEndMs: viewStartMs + windowSpanMs

                                        function msToX(ms) {
                                            return ((ms - viewStartMs) / Math.max(1, windowSpanMs)) * width
                                        }
                                        function xToMs(px) {
                                            return Math.max(0, Math.min(totalMs, viewStartMs + (px / Math.max(1, width)) * windowSpanMs))
                                        }

                                        onPeaksChanged: requestPaint()
                                        onWidthChanged: requestPaint()
                                        onViewStartMsChanged: requestPaint()
                                        onPaint: {
                                            var ctx = getContext("2d")
                                            ctx.clearRect(0, 0, width, height)
                                            var playheadX = msToX(player.position)

                                            // 1. Waveform peaks in visible window
                                            if (peaks && peaks.length > 0) {
                                                for (var x = 0; x < width; x += 3) {
                                                    var tMs = xToMs(x)
                                                    var pIdx = Math.min(peaks.length - 1, Math.max(0, Math.floor(tMs / totalMs * peaks.length)))
                                                    var peak = peaks[pIdx]
                                                    var h = Math.max(3, peak * (height - 22))
                                                    ctx.fillStyle = x <= playheadX ? "#5EA482" : "#CBE0D3"
                                                    ctx.fillRect(x, (height - 16 - h) / 2, 2, h)
                                                }
                                            } else {
                                                ctx.fillStyle = "#D6E4DA"
                                                ctx.fillRect(0, (height - 16) / 2, width, 2)
                                            }

                                            // 2. Subtitle cue blocks along bottom track
                                            var blockTop = height - 24
                                            var blockH = 22
                                            ctx.font = "10px " + window.uiFont
                                            for (var i = 0; i < cues.length; i++) {
                                                var c = cues[i]
                                                var cStart = (i === selected && dirty) ? Number(startEdit.text) : c.start_ms
                                                var cEnd = (i === selected && dirty) ? Number(endEdit.text) : c.end_ms
                                                if (cEnd < viewStartMs || cStart > viewEndMs) continue
                                                var bx1 = Math.max(0, msToX(cStart))
                                                var bx2 = Math.min(width, msToX(cEnd))
                                                var bw = Math.max(3, bx2 - bx1)
                                                var isSel = (i === selected)
                                                var isLow = isLowConfidence(c)

                                                ctx.fillStyle = isSel
                                                    ? (isLow ? "rgba(234, 88, 12, 0.34)" : "rgba(45, 122, 86, 0.32)")
                                                    : (isLow ? "rgba(245, 158, 11, 0.22)" : "rgba(45, 122, 86, 0.14)")
                                                ctx.fillRect(bx1, blockTop, bw, blockH)

                                                ctx.strokeStyle = isSel
                                                    ? (isLow ? "#C2410C" : "#1B5439")
                                                    : (isLow ? "#F59E0B" : "#74B093")
                                                ctx.lineWidth = isSel ? 1.5 : 1
                                                ctx.strokeRect(bx1 + 0.5, blockTop + 0.5, Math.max(2, bw - 1), blockH - 1)

                                                if (isSel && bw >= 10) {
                                                    // Crisp left & right drag handles
                                                    ctx.fillStyle = isLow ? "#C2410C" : "#1B5439"
                                                    ctx.fillRect(bx1, blockTop, 4, blockH)
                                                    ctx.fillRect(bx1 + bw - 4, blockTop, 4, blockH)
                                                }
                                                if (bw > 44) {
                                                    var label = (c.source_text || "").replace(/\n/g, " ")
                                                    if (label.length > 26) label = label.slice(0, 25) + "…"
                                                    ctx.save()
                                                    ctx.beginPath()
                                                    ctx.rect(bx1 + 6, blockTop, bw - 12, blockH)
                                                    ctx.clip()
                                                    ctx.fillStyle = isLow ? "#9A3412" : "#18261F"
                                                    ctx.fillText(label, bx1 + 7, blockTop + 14)
                                                    ctx.restore()
                                                }
                                            }

                                            // 3. Crisp playhead cursor
                                            if (playheadX >= 0 && playheadX <= width) {
                                                ctx.fillStyle = "#18261F"
                                                ctx.fillRect(Math.max(0, Math.min(width - 2, playheadX - 1)), 0, 2, height)
                                            }
                                        }

                                        MouseArea {
                                            id: waveMouse
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            function hitHandle(mx, my) {
                                                if (!currentCue || selected < 0 || my < wave.height - 28) return ""
                                                var cStart = dirty ? Number(startEdit.text) : currentCue.start_ms
                                                var cEnd = dirty ? Number(endEdit.text) : currentCue.end_ms
                                                var x1 = wave.msToX(cStart)
                                                var x2 = wave.msToX(cEnd)
                                                if (Math.abs(mx - x1) <= 9) return "start"
                                                if (Math.abs(mx - x2) <= 9) return "end"
                                                return ""
                                            }
                                            cursorShape: (wave.dragMode === "start" || wave.dragMode === "end"
                                                || hitHandle(mouseX, mouseY) !== "")
                                                ? Qt.SizeHorCursor
                                                : Qt.PointingHandCursor
                                            onPressed: function(mouse) {
                                                var edge = hitHandle(mouse.x, mouse.y)
                                                if (edge !== "") {
                                                    wave.frozenCenterMs = wave.viewStartMs + wave.windowSpanMs / 2
                                                    wave.dragMode = edge
                                                    return
                                                }
                                                // Click on a cue block selects it
                                                if (mouse.y >= wave.height - 26) {
                                                    var clickedMs = wave.xToMs(mouse.x)
                                                    for (var i = 0; i < cues.length; i++) {
                                                        if (clickedMs >= cues[i].start_ms && clickedMs <= cues[i].end_ms) {
                                                            selectCue(i)
                                                            return
                                                        }
                                                    }
                                                }
                                                wave.dragMode = "seek"
                                                seekTo(wave.xToMs(mouse.x))
                                            }
                                            onPositionChanged: function(mouse) {
                                                if (!pressed) return
                                                var t = Math.round(wave.xToMs(mouse.x))
                                                if (wave.dragMode === "start" && currentCue) {
                                                    var maxStart = Math.max(0, Number(endEdit.text) - 100)
                                                    var nextStart = Math.max(0, Math.min(maxStart, t))
                                                    editorLoading = true
                                                    startEdit.text = nextStart.toString()
                                                    editorLoading = false
                                                    dirty = true
                                                    wave.requestPaint()
                                                } else if (wave.dragMode === "end" && currentCue) {
                                                    var minEnd = Number(startEdit.text) + 100
                                                    var nextEnd = Math.max(minEnd, Math.min(Math.round(wave.totalMs), t))
                                                    editorLoading = true
                                                    endEdit.text = nextEnd.toString()
                                                    editorLoading = false
                                                    dirty = true
                                                    wave.requestPaint()
                                                } else if (wave.dragMode === "seek") {
                                                    pendingSeekMs = t
                                                    if (!scrubTimer.running) scrubTimer.start()
                                                }
                                            }
                                            onReleased: {
                                                if (wave.dragMode === "start" || wave.dragMode === "end") {
                                                    wave.dragMode = ""
                                                    saveCue()
                                                    wave.requestPaint()
                                                    return
                                                }
                                                wave.dragMode = ""
                                                if (pendingSeekMs >= 0) {
                                                    scrubTimer.stop()
                                                    seekTo(pendingSeekMs)
                                                    pendingSeekMs = -1
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // ── RIGHT COLUMN: Searchable Cue List + Cue Inspector ─
                        SplitView {
                            SplitView.preferredWidth: 520
                            SplitView.minimumWidth: 360
                            orientation: Qt.Vertical
                            handle: Item {
                                implicitHeight: 10
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 36
                                    height: 3
                                    radius: 2
                                    color: window.borderStrong
                                }
                            }

                            // Top: Searchable Subtitle Cues Card
                            Rectangle {
                                SplitView.fillHeight: true
                                SplitView.minimumHeight: 220
                                radius: 12
                                color: window.bgCard
                                border.color: window.borderSubtle
                                border.width: 1

                                ColumnLayout {
                                    anchors.fill: parent
                                    anchors.margins: 12
                                    spacing: 10

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Text {
                                            text: "Subtitles"
                                            font.pixelSize: 14
                                            font.weight: Font.DemiBold
                                            color: window.inkPrimary
                                        }
                                        Rectangle {
                                            implicitHeight: 22
                                            implicitWidth: cueCountLbl.implicitWidth + 16
                                            radius: 11
                                            color: window.accentSoft
                                            border.color: "#B6DEC6"
                                            border.width: 1
                                            Text {
                                                id: cueCountLbl
                                                anchors.centerIn: parent
                                                text: filteredCues.length === cues.length
                                                    ? cues.length.toString()
                                                    : filteredCues.length + " / " + cues.length
                                                font.pixelSize: 11
                                                font.weight: Font.DemiBold
                                                color: window.accentInk
                                            }
                                        }
                                        Item { Layout.fillWidth: true }
                                        Button {
                                            id: warnFilterBtn
                                            hoverEnabled: true
                                            implicitHeight: 26
                                            leftPadding: 9
                                            rightPadding: 9
                                            onClicked: onlyWarnings = !onlyWarnings
                                            ToolTip.visible: hovered
                                            ToolTip.delay: 400
                                            ToolTip.text: "Filter cues with timing or line-length warnings (e.g. fast reading speed, long lines)"
                                            contentItem: Text {
                                                text: "⚠ Warnings · " + warningCount
                                                font.family: window.uiFont
                                                font.pixelSize: 11
                                                font.weight: onlyWarnings ? Font.Bold : Font.DemiBold
                                                color: onlyWarnings || warningCount > 0
                                                    ? window.warnInk
                                                    : window.inkSecondary
                                                horizontalAlignment: Text.AlignHCenter
                                                verticalAlignment: Text.AlignVCenter
                                            }
                                            background: Rectangle {
                                                radius: 13
                                                color: onlyWarnings
                                                    ? "#FDE68A"
                                                    : warnFilterBtn.hovered
                                                        ? (warningCount > 0 ? "#FEF0C7" : window.bgHover)
                                                        : (warningCount > 0 ? window.warnBg : window.bgSubtle)
                                                border.color: onlyWarnings
                                                    ? "#D97706"
                                                    : (warningCount > 0 ? window.warnBorder : window.borderSubtle)
                                                border.width: onlyWarnings ? 1.5 : 1
                                            }
                                        }
                                        Button {
                                            id: lowConfFilterBtn
                                            hoverEnabled: true
                                            implicitHeight: 26
                                            leftPadding: 9
                                            rightPadding: 9
                                            onClicked: onlyLowConfidence = !onlyLowConfidence
                                            ToolTip.visible: hovered
                                            ToolTip.delay: 400
                                            ToolTip.text: cues.length > 0 && !hasAnyConfidence
                                                ? "No confidence scores saved yet. Use ⋯ → Re-transcribe full video… to compute Whisper confidence."
                                                : "Filter cues with recognition confidence below 65%"
                                            contentItem: Row {
                                                spacing: 5
                                                Rectangle {
                                                    width: 7
                                                    height: 7
                                                    radius: 4
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    color: onlyLowConfidence || lowConfidenceCount > 0
                                                        ? window.lowConfBar
                                                        : window.inkMuted
                                                }
                                                Text {
                                                    text: (cues.length > 0 && !hasAnyConfidence)
                                                        ? "Low conf · —"
                                                        : ("Low conf · " + lowConfidenceCount)
                                                    font.family: window.uiFont
                                                    font.pixelSize: 11
                                                    font.weight: onlyLowConfidence ? Font.Bold : Font.DemiBold
                                                    color: onlyLowConfidence || lowConfidenceCount > 0
                                                        ? window.lowConfBadgeInk
                                                        : window.inkSecondary
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }
                                            }
                                            background: Rectangle {
                                                radius: 13
                                                color: onlyLowConfidence
                                                    ? window.lowConfBadgeBg
                                                    : lowConfFilterBtn.hovered
                                                        ? (lowConfidenceCount > 0 ? window.lowConfHover : window.bgHover)
                                                        : (lowConfidenceCount > 0 ? window.lowConfBg : window.bgSubtle)
                                                border.color: onlyLowConfidence
                                                    ? window.lowConfBar
                                                    : (lowConfidenceCount > 0 ? window.lowConfBorder : window.borderSubtle)
                                                border.width: onlyLowConfidence ? 1.5 : 1
                                            }
                                        }
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 6
                                        StyledField {
                                            Layout.fillWidth: true
                                            implicitHeight: 30
                                            placeholderText: "Filter text or speaker…"
                                            text: cueSearch
                                            onTextEdited: cueSearch = text
                                        }
                                        SecondaryButton {
                                            text: "+ Cue"
                                            implicitHeight: 30
                                            leftPadding: 9
                                            rightPadding: 9
                                            enabled: !!snapshot && !appState.busy
                                            onClicked: insertCueAtPlayhead()
                                        }
                                        SecondaryButton {
                                            text: "Find"
                                            implicitHeight: 30
                                            leftPadding: 9
                                            rightPadding: 9
                                            enabled: cues.length > 0 && !appState.busy
                                            onClicked: findReplaceDialog.open()
                                        }
                                        SecondaryButton {
                                            text: "Shift"
                                            implicitHeight: 30
                                            leftPadding: 9
                                            rightPadding: 9
                                            enabled: cues.length > 0 && !appState.busy
                                            onClicked: shiftDialog.open()
                                        }
                                    }

                                    ListView {
                                        id: cueList
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        clip: true
                                        spacing: 6
                                        model: filteredCues
                                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                                        delegate: Item {
                                            required property var modelData
                                            width: ListView.view.width
                                            height: 78
                                            property var cueObj: modelData.cue
                                            property int origIdx: modelData.origIndex
                                            property bool isSelected: selected === origIdx
                                            property bool isPlayingCue: activeCueId === cueObj.id
                                            property bool hasConf: hasConfidence(cueObj)
                                            property bool lowConf: isLowConfidence(cueObj)

                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 9
                                                color: isSelected
                                                    ? (lowConf ? window.lowConfSelected : window.bgSelected)
                                                    : cueMouse.containsMouse
                                                        ? (lowConf ? window.lowConfHover : window.bgSubtle)
                                                        : lowConf
                                                            ? window.lowConfBg
                                                            : isPlayingCue ? "#EBF7EF"
                                                            : window.bgCanvas
                                                border.color: isSelected
                                                    ? (lowConf ? window.lowConfBar : window.accent)
                                                    : lowConf
                                                        ? window.lowConfBorder
                                                        : isPlayingCue ? "#8CC9A7"
                                                        : window.borderSubtle
                                                border.width: isSelected || lowConf ? 1.5 : 1

                                                // Active playback or low-confidence left accent bar
                                                Rectangle {
                                                    visible: isPlayingCue || lowConf
                                                    anchors.left: parent.left
                                                    anchors.top: parent.top
                                                    anchors.bottom: parent.bottom
                                                    anchors.margins: 6
                                                    width: 3
                                                    radius: 2
                                                    color: lowConf ? window.lowConfBar : window.accent
                                                }

                                                ColumnLayout {
                                                    anchors.fill: parent
                                                    anchors.leftMargin: (isPlayingCue || lowConf) ? 16 : 11
                                                    anchors.rightMargin: 11
                                                    anchors.topMargin: 8
                                                    anchors.bottomMargin: 8
                                                    spacing: 4

                                                    RowLayout {
                                                        Layout.fillWidth: true
                                                        spacing: 6
                                                        Text {
                                                            textFormat: Text.PlainText
                                                            text: stamp(cueObj.start_ms) + " → " + stamp(cueObj.end_ms)
                                                            font.family: "Menlo"
                                                            font.pixelSize: 11
                                                            font.weight: Font.DemiBold
                                                            color: lowConf ? window.lowConfBadgeInk : window.accentInk
                                                        }
                                                        Rectangle {
                                                            visible: speakerNames(cueObj.speaker_ids).length > 0
                                                            implicitHeight: 20
                                                            implicitWidth: spChipRow.implicitWidth + 12
                                                            radius: 10
                                                            color: window.bgCard
                                                            border.color: window.borderSubtle
                                                            border.width: 1
                                                            Row {
                                                                id: spChipRow
                                                                anchors.centerIn: parent
                                                                spacing: 5
                                                                Rectangle {
                                                                    visible: speakerColor(cueObj.speaker_ids).length > 0
                                                                    width: 8
                                                                    height: 8
                                                                    radius: 4
                                                                    anchors.verticalCenter: parent.verticalCenter
                                                                    color: speakerColor(cueObj.speaker_ids) || "transparent"
                                                                    border.color: "#44000000"
                                                                    border.width: 0.75
                                                                }
                                                                Text {
                                                                    id: spChipLbl
                                                                    textFormat: Text.PlainText
                                                                    text: speakerNames(cueObj.speaker_ids)
                                                                    font.pixelSize: 10
                                                                    font.weight: Font.Medium
                                                                    color: window.inkSecondary
                                                                }
                                                            }
                                                        }
                                                        Item { Layout.fillWidth: true }
                                                        Rectangle {
                                                            visible: hasConf
                                                            implicitHeight: 20
                                                            implicitWidth: confChipLbl.implicitWidth + 12
                                                            radius: 10
                                                            color: lowConf ? window.lowConfBadgeBg : window.bgCard
                                                            border.color: lowConf ? window.lowConfBorder : window.borderSubtle
                                                            border.width: 1
                                                            Text {
                                                                id: confChipLbl
                                                                anchors.centerIn: parent
                                                                textFormat: Text.PlainText
                                                                text: formatConfidence(cueObj)
                                                                font.family: "Menlo"
                                                                font.pixelSize: 10
                                                                font.weight: lowConf ? Font.Bold : Font.Medium
                                                                color: lowConf ? window.lowConfBadgeInk : window.inkSecondary
                                                            }
                                                        }
                                                        Rectangle {
                                                            visible: hasFormatWarnings(cueObj)
                                                            implicitHeight: 20
                                                            implicitWidth: warnTagLbl.implicitWidth + 12
                                                            radius: 10
                                                            color: window.warnBg
                                                            border.color: window.warnBorder
                                                            border.width: 1
                                                            Text {
                                                                id: warnTagLbl
                                                                anchors.centerIn: parent
                                                                textFormat: Text.PlainText
                                                                text: shortWarningLabel(cueObj)
                                                                font.family: window.uiFont
                                                                font.pixelSize: 10
                                                                font.weight: Font.Medium
                                                                color: window.warnInk
                                                            }
                                                        }
                                                    }

                                                    Text {
                                                        Layout.fillWidth: true
                                                        property bool useRichHighlight: track === "source"
                                                            && cueObj.low_confidence_words
                                                            && cueObj.low_confidence_words.length > 0
                                                        text: useRichHighlight
                                                            ? highlightedSourceHtml(cueObj)
                                                            : (track === "source" ? cueObj.source_text : translated(cueObj.id))
                                                        textFormat: useRichHighlight ? Text.StyledText : Text.PlainText
                                                        horizontalAlignment: isRtlLanguage(track === "source" ? (snapshot ? snapshot.project.source_language : "") : track)
                                                            ? Text.AlignRight : Text.AlignLeft
                                                        font.family: window.uiFont
                                                        font.pixelSize: 13
                                                        color: window.inkPrimary
                                                        elide: Text.ElideRight
                                                        maximumLineCount: 2
                                                        wrapMode: Text.Wrap
                                                    }
                                                }

                                                MouseArea {
                                                    id: cueMouse
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: selectCue(origIdx)
                                                }
                                            }
                                        }

                                        Column {
                                            anchors.centerIn: parent
                                            width: parent.width - 32
                                            spacing: 10
                                            visible: filteredCues.length === 0
                                            Text {
                                                width: parent.width
                                                horizontalAlignment: Text.AlignHCenter
                                                wrapMode: Text.Wrap
                                                text: cues.length === 0
                                                    ? "Click Process to generate subtitles"
                                                    : (onlyLowConfidence && !hasAnyConfidence
                                                        ? "No confidence scores saved for this project yet.\nUse ⋯ → Re-transcribe full video… to score cues."
                                                        : (onlyLowConfidence && lowConfidenceCount === 0
                                                            ? "All subtitles are above 65% confidence."
                                                            : (onlyWarnings && warningCount === 0
                                                                ? "No timing or line-length warnings found."
                                                                : "No subtitles match your current filter.")))
                                                color: window.inkMuted
                                                font.pixelSize: 13
                                            }
                                            SecondaryButton {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                visible: cues.length > 0 && (onlyLowConfidence || onlyWarnings || cueSearch.length > 0)
                                                implicitHeight: 30
                                                text: "Clear filters"
                                                onClicked: {
                                                    onlyLowConfidence = false
                                                    onlyWarnings = false
                                                    cueSearch = ""
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Bottom: Cue Inspector & Editor Card
                            Rectangle {
                                SplitView.preferredHeight: 330
                                SplitView.minimumHeight: 260
                                radius: 12
                                color: window.bgCard
                                border.color: window.borderSubtle
                                border.width: 1
                                clip: true

                                ColumnLayout {
                                    anchors.fill: parent
                                    anchors.margins: 12
                                    spacing: 8
                                    enabled: !!currentCue && !appState.busy

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Text {
                                            text: currentCue ? "Edit Cue" : "Select a cue to edit"
                                            font.pixelSize: 14
                                            font.weight: Font.DemiBold
                                            color: currentCue ? window.inkPrimary : window.inkMuted
                                        }
                                        Rectangle {
                                            visible: hasConfidence(currentCue)
                                            implicitHeight: 22
                                            implicitWidth: inspConfLbl.implicitWidth + 16
                                            radius: 11
                                            color: isLowConfidence(currentCue) ? window.lowConfBadgeBg : window.accentSoft
                                            border.color: isLowConfidence(currentCue) ? window.lowConfBorder : "#B6DEC6"
                                            border.width: 1
                                            Text {
                                                id: inspConfLbl
                                                anchors.centerIn: parent
                                                text: "Confidence " + formatConfidence(currentCue)
                                                font.family: "Menlo"
                                                font.pixelSize: 11
                                                font.weight: Font.DemiBold
                                                color: isLowConfidence(currentCue) ? window.lowConfBadgeInk : window.accentInk
                                            }
                                        }
                                        Item { Layout.fillWidth: true }
                                        SecondaryButton {
                                            text: "Reprocess"
                                            implicitHeight: 28
                                            leftPadding: 10
                                            rightPadding: 10
                                            onClicked: process([Number(startEdit.text), Number(endEdit.text)])
                                        }
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 6
                                        SecondaryButton {
                                            text: "Split"
                                            implicitHeight: 28
                                            leftPadding: 10
                                            rightPadding: 10
                                            enabled: !!currentCue && (currentCue.end_ms - currentCue.start_ms >= 200)
                                            onClicked: splitCurrentCue()
                                        }
                                        SecondaryButton {
                                            text: "Merge ↓"
                                            implicitHeight: 28
                                            leftPadding: 10
                                            rightPadding: 10
                                            enabled: !!currentCue && selected >= 0 && selected + 1 < cues.length
                                            onClicked: mergeCurrentCue()
                                        }
                                        SecondaryButton {
                                            text: "Delete"
                                            implicitHeight: 28
                                            leftPadding: 10
                                            rightPadding: 10
                                            enabled: !!currentCue
                                            onClicked: deleteCurrentCue()
                                        }
                                        Item { Layout.fillWidth: true }
                                        SecondaryButton {
                                            text: "Undo"
                                            implicitHeight: 28
                                            leftPadding: 10
                                            rightPadding: 10
                                            onClicked: send({action: "undo", project: snapshot.project.id})
                                        }
                                        SecondaryButton {
                                            text: "Redo"
                                            implicitHeight: 28
                                            leftPadding: 10
                                            rightPadding: 10
                                            onClicked: send({action: "redo", project: snapshot.project.id})
                                        }
                                    }

                                    // Timing & Language Row
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Text { text: "Start"; font.pixelSize: 12; color: window.inkSecondary }
                                        StyledField {
                                            id: startEdit
                                            Layout.preferredWidth: 82
                                            implicitHeight: 30
                                            validator: IntValidator { bottom: 0 }
                                            onTextEdited: changed()
                                        }
                                        Text { text: "End"; font.pixelSize: 12; color: window.inkSecondary }
                                        StyledField {
                                            id: endEdit
                                            Layout.preferredWidth: 82
                                            implicitHeight: 30
                                            validator: IntValidator { bottom: 0 }
                                            onTextEdited: changed()
                                        }
                                        StyledField {
                                            id: languageEdit
                                            Layout.fillWidth: true
                                            implicitHeight: 30
                                            placeholderText: "Lang override (e.g. es)"
                                            onTextEdited: changed()
                                        }
                                    }

                                    // Speakers Row
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Text { text: "Speakers"; font.pixelSize: 12; color: window.inkSecondary }
                                        Text {
                                            textFormat: Text.PlainText
                                            text: speakerNames(editedSpeakerIds) || "Unassigned"
                                            Layout.fillWidth: true
                                            elide: Text.ElideRight
                                            font.weight: editedSpeakerIds.length ? Font.Medium : Font.Normal
                                            color: editedSpeakerIds.length ? window.inkPrimary : window.inkMuted
                                        }
                                        SecondaryButton {
                                            text: "Assign…"
                                            implicitHeight: 28
                                            enabled: speakers.length > 0
                                            onClicked: speakerAssignmentDialog.open()
                                        }
                                        SecondaryButton {
                                            text: "Names & Colors…"
                                            implicitHeight: 28
                                            enabled: speakers.length > 0
                                            onClicked: speakerNamesDialog.open()
                                        }
                                    }

                                    // Exact Low-Confidence Word Chips (click to select word in editor)
                                    Flow {
                                        visible: !!currentCue && currentCue.low_confidence_words && currentCue.low_confidence_words.length > 0
                                        Layout.fillWidth: true
                                        spacing: 5
                                        Text {
                                            text: "Uncertain words:"
                                            font.pixelSize: 11
                                            font.weight: Font.DemiBold
                                            color: window.lowConfBadgeInk
                                            height: 22
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                        Repeater {
                                            model: currentCue && currentCue.low_confidence_words ? currentCue.low_confidence_words : []
                                            Rectangle {
                                                required property string modelData
                                                height: 22
                                                width: uwLbl.implicitWidth + 14
                                                radius: 11
                                                color: uwMouse.containsMouse ? window.lowConfSelected : window.lowConfBadgeBg
                                                border.color: window.lowConfBorder
                                                border.width: 1
                                                Text {
                                                    id: uwLbl
                                                    anchors.centerIn: parent
                                                    text: modelData
                                                    font.pixelSize: 11
                                                    font.weight: Font.DemiBold
                                                    font.underline: true
                                                    color: window.lowConfBadgeInk
                                                }
                                                MouseArea {
                                                    id: uwMouse
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: selectWordInSource(modelData)
                                                }
                                            }
                                        }
                                    }

                                    // Original Speech TextArea (properly framed!)
                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        radius: 8
                                        color: window.bgCanvas
                                        border.color: sourceEdit.activeFocus ? window.accent : window.borderSubtle
                                        border.width: sourceEdit.activeFocus ? 1.5 : 1
                                        ScrollView {
                                            anchors.fill: parent
                                            anchors.margins: 4
                                            TextArea {
                                                id: sourceEdit
                                                placeholderText: "Original subtitle text…"
                                                placeholderTextColor: window.inkMuted
                                                color: window.inkPrimary
                                                font.family: window.uiFont
                                                font.pixelSize: 13
                                                horizontalAlignment: isRtlLanguage(snapshot ? snapshot.project.source_language : "")
                                                    ? TextEdit.AlignRight : TextEdit.AlignLeft
                                                wrapMode: TextEdit.Wrap
                                                textFormat: TextEdit.PlainText
                                                background: null
                                                onTextChanged: changed()
                                            }
                                        }
                                    }

                                    // Translation TextArea (when previewing a translated track)
                                    Rectangle {
                                        visible: track !== "source"
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        radius: 8
                                        color: window.bgCanvas
                                        border.color: translationEdit.activeFocus ? window.accent : window.borderSubtle
                                        border.width: translationEdit.activeFocus ? 1.5 : 1
                                        ScrollView {
                                            anchors.fill: parent
                                            anchors.margins: 4
                                            TextArea {
                                                id: translationEdit
                                                placeholderText: "Translated subtitle text…"
                                                placeholderTextColor: window.inkMuted
                                                color: window.inkPrimary
                                                font.family: window.uiFont
                                                font.pixelSize: 13
                                                horizontalAlignment: isRtlLanguage(track)
                                                    ? TextEdit.AlignRight : TextEdit.AlignLeft
                                                wrapMode: TextEdit.Wrap
                                                textFormat: TextEdit.PlainText
                                                background: null
                                                onTextChanged: changed()
                                            }
                                        }
                                    }

                                    // Warnings & Translation Review Footer
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Text {
                                            Layout.fillWidth: true
                                            elide: Text.ElideRight
                                            font.pixelSize: 11
                                            color: window.warnInk
                                            text: {
                                                var warn = currentCue && currentCue.warnings.length ? currentCue.warnings.join(" · ") : ""
                                                if (track !== "source" && currentCue && activeTrack) {
                                                    var t = activeTrack.cues.find(function(t) { return t.cue_id === currentCue.id })
                                                    if (t && t.stale) return "Source changed — confirm translation review."
                                                    if (translationEdit.text.split("\n").length > 2) return "Translation has >2 lines — consider tightening."
                                                }
                                                return warn
                                            }
                                        }
                                        PrimaryButton {
                                            visible: track !== "source"
                                            implicitHeight: 28
                                            text: "Confirm review"
                                            onClicked: { dirty = true; saveCue(true) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ─── Calm Bottom Status & Progress Footer ─────────────────────────
            Rectangle {
                Layout.fillWidth: true
                height: 38
                color: window.bgHeader
                Rectangle { anchors.top: parent.top; width: parent.width; height: 1; color: window.borderSubtle }
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 18
                    anchors.rightMargin: 18
                    spacing: 12

                    BusyIndicator {
                        running: appState.busy
                        visible: appState.busy
                        implicitWidth: 18
                        implicitHeight: 18
                    }
                    Text {
                        text: appState.message
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        font.family: window.uiFont
                        font.pixelSize: 12
                        color: window.inkSecondary
                    }
                    Text {
                        visible: appState.busy && startedAt > 0
                        text: Math.floor(elapsedSeconds) + "s elapsed"
                            + (appState.progress > 0.08 && appState.progress < 1
                                ? " · ~" + Math.ceil((Date.now() - stageStartedAt) / 1000 / appState.progress * (1 - appState.progress)) + "s remaining"
                                : "")
                        font.family: "Menlo"
                        font.pixelSize: 11
                        color: window.inkMuted
                    }
                    ProgressBar {
                        visible: appState.busy
                        Layout.preferredWidth: 200
                        value: appState.progress
                        indeterminate: appState.progress === 0
                        background: Rectangle {
                            implicitHeight: 6
                            radius: 3
                            color: window.bgSubtle
                        }
                        contentItem: Item {
                            implicitHeight: 6
                            Rectangle {
                                width: parent.parent.indeterminate ? parent.width * 0.35 : parent.parent.visualPosition * parent.width
                                x: parent.parent.indeterminate ? (Date.now() % 1200) / 1200 * (parent.width - width) : 0
                                height: parent.height
                                radius: 3
                                color: window.accent
                            }
                        }
                    }
                    DangerButton {
                        visible: appState.busy
                        implicitHeight: 26
                        leftPadding: 10
                        rightPadding: 10
                        text: "Cancel"
                        onClicked: send({action: "cancel"})
                    }
                }
            }
        }

        // Window-wide Drag & Drop Video Import
        DropArea {
            id: windowDrop
            anchors.fill: parent
            onDropped: function(drop) {
                if (drop.hasUrls && !appState.busy) {
                    if (drop.urls.length > 1) {
                        var urls = []
                        for (var i = 0; i < drop.urls.length; i++) {
                            urls.push(drop.urls[i].toString())
                        }
                        pendingBatchImportUrls = urls
                        batchImportDialog.open()
                    } else if (drop.urls.length === 1) {
                        send({action: "probe", path: drop.urls[0].toString()})
                    }
                }
            }
        }
        Rectangle {
            visible: windowDrop.containsDrag && !appState.busy
            anchors.fill: parent
            anchors.margins: 16
            radius: 16
            color: "#E8F4ECE6"
            border.color: window.accent
            border.width: 2.5
            Column {
                anchors.centerIn: parent
                spacing: 8
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Drop video(s) to import"; font.pixelSize: 22; font.weight: Font.Bold; color: window.accentInk }
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: "MP4 · MOV · MKV · Drop multiple files for Batch Queue"; font.pixelSize: 13; color: window.inkSecondary }
            }
        }
    }

    // ─── Dialogs ──────────────────────────────────────────────────────────────
    Connections {
        target: backend
        function onStateChanged() {
            if (appState.probe && !importDialog.opened) importDialog.open()
            if (appState.preflight_id && appState.preflight_id !== seenPreflight) {
                seenPreflight = appState.preflight_id
                preflightDialog.open()
            }
            if (appState.imported_ids && appState.imported_ids.length > 0) {
                var sig = appState.imported_ids.join(",")
                if (sig !== lastHandledImportedIds) {
                    lastHandledImportedIds = sig
                    var merged = selectedBatchIds.slice()
                    for (var i = 0; i < appState.imported_ids.length; i++) {
                        if (merged.indexOf(appState.imported_ids[i]) < 0) {
                            merged.push(appState.imported_ids[i])
                        }
                    }
                    selectedBatchIds = merged
                    if (!batchQueueDialog.opened) batchQueueDialog.open()
                }
            }
        }
    }

    ModalDialog {
        id: importDialog
        title: "Import Video"
        width: 580
        onOpened: {
            sourceLanguagePicker.currentIndex = 0
            importTargetsPicker.selectedCodes = ["en"]
            importTargetsPicker.searchQuery = ""
        }
        ColumnLayout {
            width: parent.width
            spacing: 12
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 38
                radius: 8
                color: window.bgSubtle
                Text {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: Text.AlignVCenter
                    text: appState.probe ? appState.probe.path.toString().split("/").pop() : ""
                    elide: Text.ElideMiddle
                    font.weight: Font.DemiBold
                    color: window.inkPrimary
                }
            }
            Text { text: "Audio stream"; font.weight: Font.Medium; color: window.inkSecondary }
            Dropdown {
                id: audioStream
                Layout.fillWidth: true
                model: appState.probe
                    ? appState.probe.info.audio_streams.map(function(s) {
                        return "#" + s.index + " · " + s.language + " · " + s.codec + " · " + s.channels + " ch"
                    }) : []
            }
            Text { text: "Spoken language"; font.weight: Font.Medium; color: window.inkSecondary }
            Dropdown {
                id: sourceLanguagePicker
                Layout.fillWidth: true
                model: window.spokenLanguageOptions()
                textRole: "label"
                valueRole: "code"
                currentIndex: 0
            }
            Text { text: "Translate to"; font.weight: Font.Medium; color: window.inkSecondary }
            TargetLanguagePicker {
                id: importTargetsPicker
                Layout.fillWidth: true
                selectedCodes: ["en"]
                controlsEnabled: !appState.busy
            }
            Text { text: "Recognition model"; font.weight: Font.Medium; color: window.inkSecondary }
            Dropdown {
                id: qualityPreset
                Layout.fillWidth: true
                model: [
                    "Whisper small",
                    "Whisper small Q5 (fast · CoreML NPU)",
                    "Whisper large-v3-turbo",
                    "Whisper turbo Q5 (fast · CoreML NPU)",
                    "Whisper turbo Q8 (CoreML NPU)",
                    "Parakeet TDT v3 (fastest · 25 EU langs)",
                    "Parakeet CTC 1.1B (fastest · EN only)",
                    "Nemotron 3.5 ASR"
                ]
                currentIndex: Math.max(0, [
                    "whisper-small", "whisper-small-q5", "whisper-turbo",
                    "whisper-turbo-q5", "whisper-turbo-q8", "parakeet-tdt-0-6b-v3",
                    "parakeet-ctc-1-1b", "nemotron-3-5"
                ].indexOf(selectedAsrId))
                onActivated: selectedAsrId = [
                    "whisper-small", "whisper-small-q5", "whisper-turbo",
                    "whisper-turbo-q5", "whisper-turbo-q8", "parakeet-tdt-0-6b-v3",
                    "parakeet-ctc-1-1b", "nemotron-3-5"
                ][currentIndex]
            }
            Text { text: "Output folder (optional)"; font.weight: Font.Medium; color: window.inkSecondary }
            StyledField { id: outputFolder; Layout.fillWidth: true; placeholderText: "Defaults to the source video folder" }
            Text {
                text: "Models download once and run 100% offline. Your media is never uploaded."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                font.pixelSize: 12
                color: window.inkMuted
            }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: importDialog.close() }
                PrimaryButton {
                    text: "Create Project"
                    enabled: !appState.busy
                    onClicked: {
                        activePage = "editor"
                        send({
                            action: "import",
                            path: appState.probe.path,
                            source: sourceLanguagePicker.currentValue || "auto",
                            targets: importTargetsPicker.selectedCodes.join(","),
                            stream: appState.probe.info.audio_streams[audioStream.currentIndex].index,
                            output: outputFolder.text
                        })
                        importDialog.close()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: preflightDialog
        title: "Before Processing"
        width: 540
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text { text: "Processing could not start yet."; font.weight: Font.DemiBold; color: window.inkPrimary }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: preflightText.implicitHeight + 20
                radius: 8
                color: window.warnBg
                border.color: window.warnBorder
                Text {
                    id: preflightText
                    anchors.fill: parent
                    anchors.margins: 10
                    wrapMode: Text.Wrap
                    color: window.warnInk
                    text: appState.preflight
                        ? (appState.preflight.missing_models.length
                            ? "Missing models:\n• " + appState.preflight.missing_models.join("\n• ") + "\n\n"
                            : "") + appState.preflight.errors.join("\n")
                        : ""
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Processing Settings"; onClicked: { preflightDialog.close(); settingsDialog.open() } }
                PrimaryButton { text: "Open Models"; onClicked: { preflightDialog.close(); modelsDialog.open() } }
            }
        }
    }

    ModalDialog {
        id: retranscribeDialog
        title: "Re-transcribe Full Video?"
        width: 480
        ColumnLayout {
            width: parent.width
            spacing: 14
            Text {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: window.inkSecondary
                text: "This regenerates all source subtitles using your currently selected recognition model. Matching manual translations are preserved for review, and a backup snapshot is saved in the project cache."
            }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: retranscribeDialog.close() }
                PrimaryButton {
                    text: "Re-transcribe"
                    onClicked: {
                        retranscribeDialog.close()
                        process([0, snapshot.project.duration_ms])
                    }
                }
            }
        }
    }

    ModalDialog {
        id: modelsDialog
        title: "Local Models"
        width: 720
        ColumnLayout {
            width: modelsDialog.availableWidth
            spacing: 12

            // Installed Models Summary with Disk Usage & Uninstall
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    text: "Installed on this Mac"
                    font.weight: Font.DemiBold
                    color: window.inkPrimary
                }
                Rectangle {
                    visible: appState.models_total_bytes > 0
                    implicitHeight: 22
                    implicitWidth: diskTotLbl.implicitWidth + 14
                    radius: 11
                    color: window.bgSubtle
                    border.color: window.borderSubtle
                    border.width: 1
                    Text {
                        id: diskTotLbl
                        anchors.centerIn: parent
                        text: formatBytes(appState.models_total_bytes) + " used"
                        font.family: "Menlo"
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        color: window.inkSecondary
                    }
                }
                Item { Layout.fillWidth: true }
                GhostButton {
                    text: "Quick Setup Wizard…"
                    implicitHeight: 28
                    onClicked: {
                        modelsDialog.close()
                        onboardingDialog.open()
                    }
                }
            }

            ScrollView {
                id: installedModelsScroll
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(230, Math.max(42, installedModelsCol.implicitHeight + 2))
                clip: true
                ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                ColumnLayout {
                    id: installedModelsCol
                    width: installedModelsScroll.availableWidth
                    spacing: 6
                    Repeater {
                        model: appState.models
                        Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: 38
                            radius: 9
                            color: window.bgCanvas
                            border.color: window.borderSubtle
                            border.width: 1
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 8
                                spacing: 8
                                Text {
                                    text: "✓"
                                    color: window.accent
                                    font.bold: true
                                }
                                Text {
                                    text: modelData.name
                                    font.weight: Font.Medium
                                    color: window.inkPrimary
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                }
                                Rectangle {
                                    implicitHeight: 20
                                    implicitWidth: famLbl.implicitWidth + 12
                                    radius: 10
                                    color: window.accentSoft
                                    Text {
                                        id: famLbl
                                        anchors.centerIn: parent
                                        text: modelData.family
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                        color: window.accentInk
                                    }
                                }
                                Text {
                                    text: formatBytes(modelData.disk_bytes || 0)
                                    font.family: "Menlo"
                                    font.pixelSize: 11
                                    color: window.inkSecondary
                                }
                                GhostButton {
                                    text: "Uninstall"
                                    implicitHeight: 26
                                    leftPadding: 8
                                    rightPadding: 8
                                    enabled: !appState.busy
                                    onClicked: {
                                        pendingRemoveModelId = modelData.id
                                        pendingRemoveModelName = modelData.name
                                        removeModelDialog.open()
                                    }
                                }
                            }
                        }
                    }
                    Text {
                        visible: !appState.models || appState.models.length === 0
                        text: "No models installed yet. Use Quick Setup Wizard or choose a model below to download."
                        color: window.inkMuted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
            }

            Rectangle { Layout.fillWidth: true; height: 1; color: window.borderSubtle }

            // NVIDIA Parakeet / Nemotron Section
            Text { text: "Fastest Speech Recognition (NVIDIA Metal GPU)"; font.weight: Font.DemiBold; color: window.inkSecondary; font.pixelSize: 12 }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                SecondaryButton { text: "Parakeet TDT v3 (25 EU)"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "parakeet-tdt"}) }
                SecondaryButton { text: "Parakeet CTC (EN)"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "parakeet-ctc"}) }
                SecondaryButton { text: "Nemotron 3.5 ASR"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "nemotron"}) }
                SecondaryButton { text: "Speaker Diarization"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "diarization"}) }
            }

            // Whisper Section
            Text { text: "All 99 Languages — Whisper (CoreML NPU + Metal GPU)"; font.weight: Font.DemiBold; color: window.inkSecondary; font.pixelSize: 12 }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                SecondaryButton { text: "Turbo Q5 (Recommended)"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "turbo-q5"}) }
                SecondaryButton { text: "Small Q5 (Fast)"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "small-q5"}) }
                SecondaryButton { text: "Turbo Q8"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "turbo-q8"}) }
                SecondaryButton { text: "Small FP16"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "small"}) }
                SecondaryButton { text: "Turbo FP16"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "turbo"}) }
            }

            // Translation Section
            RowLayout {
                Layout.fillWidth: true
                Text { text: "Offline Translation (CTranslate2 INT8)"; font.weight: Font.DemiBold; color: window.inkSecondary; font.pixelSize: 12; Layout.fillWidth: true }
                GhostButton { text: "Load manifest…"; implicitHeight: 26; enabled: !appState.busy; onClicked: manifestDialog.open() }
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                SecondaryButton { text: "NLLB-200 600M (Best HE/EU)"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "nllb"}) }
                SecondaryButton { text: "M2M100 418M (Fast)"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "m2m100"}) }
                SecondaryButton { text: "MADLAD 3B (Large)"; enabled: !appState.busy; onClicked: send({action: "model_info", preset: "madlad"}) }
            }

            // Selected Manifest Inspection Card
            Rectangle {
                visible: !!appState.manifest
                Layout.fillWidth: true
                implicitHeight: manifestCol.implicitHeight + 24
                radius: 10
                color: window.bgSubtle
                border.color: "#B6DEC6"
                ColumnLayout {
                    id: manifestCol
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 6
                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: appState.manifest ? appState.manifest.name : ""
                            font.weight: Font.Bold
                            font.pixelSize: 14
                            color: window.inkPrimary
                            Layout.fillWidth: true
                        }
                        Text {
                            text: appState.manifest
                                ? (appState.manifest.files.reduce(function(n, f) { return n + f.size_bytes }, 0) / 1e6).toFixed(0) + " MB"
                                : ""
                            font.family: "Menlo"
                            font.weight: Font.DemiBold
                            color: window.accentInk
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: window.inkSecondary
                        text: appState.manifest
                            ? "License: " + appState.manifest.license + "  ·  Files: " + appState.manifest.files.length + "  ·  SHA-256 verified"
                            : ""
                    }
                    PrimaryButton {
                        text: "Download & Verify"
                        enabled: !appState.busy
                        onClicked: send({action: "install_model", manifest: appState.manifest})
                    }
                }
            }
        }
    }

    ModalDialog {
        id: settingsDialog
        title: "Processing Settings"
        width: 600
        onOpened: {
            settingsTargetsPicker.selectedCodes = snapshot && snapshot.project.target_languages
                ? snapshot.project.target_languages.slice()
                : []
            settingsTargetsPicker.searchQuery = ""
            if (!appState.busy) send({action: "capabilities"})
        }
        ColumnLayout {
            width: parent.width
            spacing: 10

            Text { text: "Recognition model"; font.weight: Font.Medium; color: window.inkSecondary }
            Dropdown {
                id: asrModel
                Layout.fillWidth: true
                model: appState.models.filter(function(m) { return m.family === "whisper" || m.family === "nemotron" })
                textRole: "name"
                valueRole: "id"
                currentIndex: model.findIndex(function(m) { return m.id === selectedAsrId })
                displayText: currentIndex < 0 ? selectedAsrId + " (not installed)" : currentText
                onActivated: selectedAsrId = currentValue
            }
            Text {
                visible: selectedAsrId === "nemotron-3-5" || selectedAsrId === "parakeet-tdt-0-6b-v3" || selectedAsrId === "parakeet-ctc-1-1b"
                text: selectedAsrId === "parakeet-tdt-0-6b-v3"
                    ? "Parakeet TDT v3 runs in fast offline batched mode across 25 European languages. Set an explicit spoken language when translating."
                    : selectedAsrId === "parakeet-ctc-1-1b"
                    ? "Parakeet CTC 1.1B is a non-autoregressive English-only model for maximum speed."
                    : "Nemotron 3.5 requires an explicit spoken language at import. Use Whisper for Hebrew or Auto."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                font.pixelSize: 12
                color: window.inkMuted
            }

            StyledCheckBox {
                id: detectSpeakers
                text: "Identify speakers (Nemotron 3 Diarization · up to 8 speakers)"
                checked: appState.settings ? !!appState.settings.diarize : false
            }

            Text { text: "Translation model"; font.weight: Font.Medium; color: window.inkSecondary }
            Dropdown {
                id: translationModel
                Layout.fillWidth: true
                model: appState.models.filter(function(m) { return m.family === "nllb" || m.family === "m2m100" || m.family === "madlad" })
                textRole: "name"
                valueRole: "id"
                currentIndex: model.findIndex(function(m) { return m.id === selectedTranslationId })
                displayText: currentIndex < 0 ? selectedTranslationId + " (not installed)" : currentText
                onActivated: selectedTranslationId = currentValue
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    Text { text: "Recognition device"; font.weight: Font.Medium; color: window.inkSecondary }
                    Dropdown {
                        id: asrDevice
                        Layout.fillWidth: true
                        model: ["auto"].concat(appState.capabilities ? appState.capabilities.transcription : ["cpu"])
                        currentIndex: Math.max(0, model.indexOf(appState.settings ? appState.settings.asr_device : "auto"))
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    Text { text: "Translation device"; font.weight: Font.Medium; color: window.inkSecondary }
                    Dropdown {
                        id: translationDevice
                        Layout.fillWidth: true
                        model: ["auto"].concat(appState.capabilities ? appState.capabilities.translation : ["cpu"])
                        currentIndex: Math.max(0, model.indexOf(appState.settings ? appState.settings.translation_device : "auto"))
                    }
                }
                ColumnLayout {
                    spacing: 4
                    Text { text: "CPU threads"; font.weight: Font.Medium; color: window.inkSecondary }
                    StyledSpinBox {
                        id: threads
                        from: 1
                        to: 64
                        value: appState.settings ? appState.settings.threads : 8
                    }
                }
            }

            Rectangle {
                visible: !!appState.capabilities
                Layout.fillWidth: true
                implicitHeight: capLbl.implicitHeight + 16
                radius: 8
                color: window.bgSubtle
                Text {
                    id: capLbl
                    anchors.fill: parent
                    anchors.margins: 8
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: window.inkSecondary
                    text: appState.capabilities
                        ? "Detected accelerators — Recognition: " + appState.capabilities.transcription.join(", ")
                          + "  ·  Translation: " + appState.capabilities.translation.join(", ")
                          + (appState.capabilities.notes && appState.capabilities.notes.length > 1 ? "\n" + appState.capabilities.notes[1] : "")
                        : ""
                }
            }

            Rectangle { visible: !!snapshot; Layout.fillWidth: true; height: 1; color: window.borderSubtle }

            RowLayout {
                visible: !!snapshot
                Layout.fillWidth: true
                spacing: 8
                Text {
                    text: "Project translation languages"
                    font.weight: Font.Medium
                    color: window.inkSecondary
                    Layout.fillWidth: true
                }
                SecondaryButton {
                    text: "Apply Languages"
                    implicitHeight: 28
                    enabled: !appState.busy
                    onClicked: send({
                        action: "targets",
                        project: snapshot.project.id,
                        targets: settingsTargetsPicker.selectedCodes.join(",")
                    })
                }
            }
            TargetLanguagePicker {
                id: settingsTargetsPicker
                visible: !!snapshot
                Layout.fillWidth: true
                controlsEnabled: !appState.busy
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 6
                spacing: 8
                GhostButton { text: "Refresh devices"; enabled: !appState.busy; onClicked: send({action: "capabilities"}) }
                GhostButton { text: "Backup DB…"; enabled: !appState.busy; onClicked: backupDialog.open() }
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: settingsDialog.close() }
                PrimaryButton {
                    text: "Save Preferences"
                    enabled: !appState.busy
                    onClicked: {
                        var payload = {action: "settings", options: processingOptions(null)}
                        if (snapshot) {
                            payload.project = snapshot.project.id
                            payload.targets = settingsTargetsPicker.selectedCodes.join(",")
                        }
                        send(payload)
                        settingsDialog.close()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: speakerAssignmentDialog
        title: "Assign Speakers"
        width: 420
        ColumnLayout {
            width: parent.width
            spacing: 10
            Text {
                text: "Select everyone speaking during this cue. Changes autosave."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                color: window.inkSecondary
            }
            Repeater {
                model: speakers
                StyledCheckBox {
                    required property var modelData
                    text: modelData.label
                    checked: editedSpeakerIds.indexOf(modelData.id) >= 0
                    onClicked: {
                        var ids = editedSpeakerIds.slice()
                        var i = ids.indexOf(modelData.id)
                        if (checked && i < 0) ids.push(modelData.id)
                        else if (!checked && i >= 0) ids.splice(i, 1)
                        editedSpeakerIds = ids
                        speakerAssignmentChanged = true
                        changed()
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                SecondaryButton {
                    text: "Clear assignment"
                    onClicked: {
                        editedSpeakerIds = []
                        speakerAssignmentChanged = true
                        changed()
                    }
                }
                Item { Layout.fillWidth: true }
                PrimaryButton { text: "Done"; onClicked: speakerAssignmentDialog.close() }
            }
        }
    }

    ModalDialog {
        id: speakerNamesDialog
        title: "Speakers & Colors"
        width: 560
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text {
                text: "Rename speakers and optionally assign subtitle colors (applied in live preview and saved as ASS styles on export)."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                color: window.inkSecondary
            }
            Repeater {
                model: speakers
                Rectangle {
                    id: speakerCard
                    required property var modelData
                    Layout.fillWidth: true
                    implicitHeight: spCardCol.implicitHeight + 18
                    radius: 10
                    color: window.bgCanvas
                    border.color: window.borderSubtle
                    border.width: 1

                    ColumnLayout {
                        id: spCardCol
                        anchors.fill: parent
                        anchors.margins: 9
                        spacing: 8

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            Rectangle {
                                implicitWidth: 16
                                implicitHeight: 16
                                radius: 8
                                color: modelData.color ? modelData.color : "#FFFFFF"
                                border.color: "#5518261F"
                                border.width: 1
                            }
                            Text {
                                text: modelData.id
                                color: window.inkMuted
                                font.family: "Menlo"
                                font.pixelSize: 11
                                Layout.preferredWidth: 74
                            }
                            StyledField {
                                id: speakerNameEdit
                                text: modelData.label
                                maximumLength: 80
                                Layout.fillWidth: true
                                implicitHeight: 32
                            }
                            PrimaryButton {
                                text: "Save Name"
                                implicitHeight: 32
                                enabled: !appState.busy && !dirty && speakerNameEdit.text.trim().length > 0
                                onClicked: send({
                                    action: "rename_speaker",
                                    project: snapshot.project.id,
                                    speaker: modelData.id,
                                    label: speakerNameEdit.text
                                })
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6
                            Text {
                                text: "Color:"
                                font.pixelSize: 11
                                color: window.inkSecondary
                            }
                            // Default / No custom color button
                            Rectangle {
                                implicitWidth: 24
                                implicitHeight: 24
                                radius: 12
                                color: "#FFFFFF"
                                border.color: !modelData.color ? window.accent : window.borderStrong
                                border.width: !modelData.color ? 2.5 : 1
                                Text {
                                    anchors.centerIn: parent
                                    text: "—"
                                    font.pixelSize: 10
                                    font.bold: true
                                    color: window.inkMuted
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    enabled: !appState.busy && !dirty
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: send({
                                        action: "set_speaker_color",
                                        project: snapshot.project.id,
                                        speaker: modelData.id,
                                        color: null
                                    })
                                }
                            }
                            Repeater {
                                model: window.speakerPalette
                                Rectangle {
                                    id: swatchRect
                                    required property string modelData
                                    property string speakerId: speakerCard.modelData.id
                                    property bool isChosen: (speakerCard.modelData.color || "").toUpperCase() === modelData
                                    implicitWidth: 24
                                    implicitHeight: 24
                                    radius: 12
                                    color: modelData
                                    border.color: isChosen ? window.inkPrimary : "#5518261F"
                                    border.width: isChosen ? 2.5 : 1
                                    Text {
                                        visible: swatchRect.isChosen
                                        anchors.centerIn: parent
                                        text: "✓"
                                        font.pixelSize: 11
                                        font.bold: true
                                        color: "#18261F"
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !appState.busy && !dirty
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: send({
                                            action: "set_speaker_color",
                                            project: snapshot.project.id,
                                            speaker: swatchRect.speakerId,
                                            color: swatchRect.modelData
                                        })
                                    }
                                }
                            }
                            Item { Layout.fillWidth: true }
                            SecondaryButton {
                                text: modelData.color ? modelData.color : "Custom…"
                                implicitHeight: 26
                                leftPadding: 9
                                rightPadding: 9
                                enabled: !appState.busy && !dirty
                                onClicked: {
                                    colorPickerSpeakerId = modelData.id
                                    if (modelData.color) {
                                        speakerColorDialog.selectedColor = modelData.color
                                    }
                                    speakerColorDialog.open()
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    ModalDialog {
        id: removeDialog
        title: "Remove from Library"
        width: 440
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text {
                text: pendingRemoveProjectTitle
                    ? ("Remove \"" + pendingRemoveProjectTitle + "\" from your library?")
                    : "Remove this project from your library?"
                font.weight: Font.DemiBold
                color: window.inkPrimary
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Text {
                text: "Your original video file on disk is never deleted."
                color: window.inkSecondary
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            StyledCheckBox { id: removeCache; text: "Also remove generated cache & waveform"; checked: true }
            StyledCheckBox { id: removeExports; text: "Also delete exported subtitle files" }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: removeDialog.close() }
                DangerButton {
                    text: "Remove Project"
                    onClicked: {
                        var targetId = pendingRemoveProjectId || (snapshot ? snapshot.project.id : "")
                        if (!targetId) {
                            removeDialog.close()
                            return
                        }
                        var deletingCurrent = !!snapshot && snapshot.project.id === targetId
                        if (deletingCurrent && dirty) {
                            dirty = false
                            autosave.stop()
                        }
                        send({
                            action: "remove",
                            project: targetId,
                            is_current: deletingCurrent,
                            cache: removeCache.checked,
                            exports: removeExports.checked
                        })
                        removeDialog.close()
                        if (deletingCurrent) {
                            settingsDialog.close()
                            activePage = "library"
                        }
                    }
                }
            }
        }
    }

    ModalDialog {
        id: exportSettings
        title: "Export Subtitles"
        width: 480
        ColumnLayout {
            width: parent.width
            spacing: 12
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    Text { text: "Export language"; font.weight: Font.Medium; color: window.inkSecondary }
                    Dropdown {
                        Layout.fillWidth: true
                        model: subtitleTracks
                        textRole: "label"
                        valueRole: "code"
                        currentIndex: Math.max(0, subtitleTracks.findIndex(function(t) { return t.code === exportLanguage }))
                        Accessible.name: "Export subtitle language"
                        onActivated: exportLanguage = currentValue
                    }
                }
                ColumnLayout {
                    Layout.preferredWidth: 165
                    spacing: 4
                    Text { text: "File format"; font.weight: Font.Medium; color: window.inkSecondary }
                    Dropdown {
                        id: exportFormatPicker
                        Layout.fillWidth: true
                        enabled: !(bilingual.checked && exportLanguage !== "source")
                        model: [
                            {code: "srt", label: "SubRip (.srt)"},
                            {code: "vtt", label: "WebVTT (.vtt)"},
                            {code: "ass", label: "Styled ASS (.ass)"}
                        ]
                        textRole: "label"
                        valueRole: "code"
                        currentIndex: (bilingual.checked && exportLanguage !== "source") || exportFormat === "ass" ? 2 : (exportFormat === "vtt" ? 1 : 0)
                        onActivated: exportFormat = currentValue
                    }
                }
            }
            Rectangle {
                visible: subtitleTracks.length === 1 || exportProblem() !== ""
                Layout.fillWidth: true
                implicitHeight: expWarn.implicitHeight + 16
                radius: 8
                color: window.warnBg
                border.color: window.warnBorder
                Text {
                    id: expWarn
                    anchors.fill: parent
                    anchors.margins: 8
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: window.warnInk
                    text: exportProblem() !== ""
                        ? exportProblem()
                        : "Only the original track is available. Add target languages in Settings and run Process to export translations."
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    Text { text: "ASS Font"; font.weight: Font.Medium; color: window.inkSecondary }
                    StyledField { id: fontEdit; text: "Arial"; Layout.fillWidth: true }
                }
                ColumnLayout {
                    spacing: 4
                    Text { text: "Size"; font.weight: Font.Medium; color: window.inkSecondary }
                    StyledSpinBox { id: fontSize; from: 8; to: 200; value: 42 }
                }
                ColumnLayout {
                    spacing: 4
                    Text { text: "Placement"; font.weight: Font.Medium; color: window.inkSecondary }
                    Dropdown { id: placement; Layout.preferredWidth: 140; model: ["Bottom center", "Top center"] }
                }
            }
            StyledCheckBox {
                id: bilingual
                text: "Include original alongside translation (bilingual ASS)"
                enabled: exportLanguage !== "source"
            }
            StyledCheckBox {
                id: rtlFixCheck
                text: "Fix RTL punctuation for Hebrew / Arabic (Unicode BiDi marks)"
                checked: isRtlLanguage(exportLanguage === "source"
                    ? (snapshot ? snapshot.project.source_language : "")
                    : exportLanguage)
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: sugCol.implicitHeight + 16
                radius: 8
                color: window.bgSubtle
                border.color: window.borderSubtle
                border.width: 1
                ColumnLayout {
                    id: sugCol
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 2
                    Text {
                        text: "Suggested filename (editable in save dialog)"
                        font.pixelSize: 11
                        color: window.inkMuted
                    }
                    Text {
                        text: suggestedExportFilename()
                        font.family: "Menlo"
                        font.pixelSize: 12
                        font.weight: Font.Medium
                        color: window.accentInk
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                }
            }
            Text {
                text: "SRT & VTT store clean text and timing (VTT works natively in browsers); ASS preserves styling & speaker colors. Mux creates a new lossless MKV/MP4 with a toggleable subtitle track."
                color: window.inkMuted
                font.pixelSize: 12
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                SecondaryButton {
                    text: "Mux into Video…"
                    enabled: !appState.busy && appState.media_state === "available" && exportProblem() === ""
                    onClicked: {
                        exportSettings.close()
                        if (appState.output_folder_url) {
                            muxDialog.currentFolder = appState.output_folder_url
                        }
                        var suggested = suggestedMuxUrl()
                        if (suggested) {
                            muxDialog.selectedFile = suggested
                        }
                        muxDialog.open()
                    }
                }
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: exportSettings.close() }
                PrimaryButton {
                    text: "Export Subtitle…"
                    enabled: !appState.busy && exportProblem() === ""
                    onClicked: {
                        exportSettings.close()
                        if (appState.output_folder_url) {
                            exportDialog.currentFolder = appState.output_folder_url
                        }
                        var suggested = suggestedExportUrl()
                        if (suggested) {
                            exportDialog.selectedFile = suggested
                        }
                        exportDialog.open()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: removeModelDialog
        title: "Uninstall Model?"
        width: 420
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text {
                text: "Remove \"" + pendingRemoveModelName + "\" from disk? You can re-download it anytime from Models."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                color: window.inkSecondary
            }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: removeModelDialog.close() }
                DangerButton {
                    text: "Uninstall"
                    onClicked: {
                        send({action: "remove_model", model_id: pendingRemoveModelId})
                        removeModelDialog.close()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: findReplaceDialog
        title: "Find & Replace"
        width: 480
        onOpened: {
            findInput.forceActiveFocus()
            findInput.selectAll()
        }
        property int previewMatches: {
            var q = findInput.text
            if (!q || !cues.length) return 0
            var rx = new RegExp(escapeRegex(q), caseSensitiveCheck.checked ? "g" : "gi")
            var total = 0
            var useTrack = findTrackPicker.currentValue || "source"
            var tr = useTrack === "source" ? null : (snapshot ? snapshot.tracks.find(function(t) { return t.language === useTrack }) : null)
            for (var i = 0; i < cues.length; i++) {
                var txt = useTrack === "source"
                    ? (cues[i].source_text || "")
                    : (tr ? (function() {
                        var hit = tr.cues.find(function(tc) { return tc.cue_id === cues[i].id })
                        return hit ? hit.text : ""
                    })() : "")
                var m = txt.match(rx)
                if (m) total += m.length
            }
            return total
        }
        ColumnLayout {
            width: parent.width
            spacing: 10
            Text { text: "Search in track"; font.weight: Font.Medium; color: window.inkSecondary }
            Dropdown {
                id: findTrackPicker
                Layout.fillWidth: true
                model: subtitleTracks
                textRole: "label"
                valueRole: "code"
                currentIndex: Math.max(0, subtitleTracks.findIndex(function(t) { return t.code === track }))
            }
            Text { text: "Find"; font.weight: Font.Medium; color: window.inkSecondary }
            StyledField { id: findInput; Layout.fillWidth: true; placeholderText: "Word or phrase to find…" }
            Text { text: "Replace with"; font.weight: Font.Medium; color: window.inkSecondary }
            StyledField { id: replaceInput; Layout.fillWidth: true; placeholderText: "Replacement text…" }
            RowLayout {
                Layout.fillWidth: true
                StyledCheckBox { id: caseSensitiveCheck; text: "Case sensitive" }
                Item { Layout.fillWidth: true }
                Text {
                    visible: findInput.text.length > 0
                    text: findReplaceDialog.previewMatches + " match(es)"
                    font.family: "Menlo"
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    color: findReplaceDialog.previewMatches > 0 ? window.accentInk : window.inkMuted
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Close"; onClicked: findReplaceDialog.close() }
                PrimaryButton {
                    text: "Replace All"
                    enabled: !!snapshot && findInput.text.length > 0 && findReplaceDialog.previewMatches > 0 && !appState.busy
                    onClicked: {
                        if (dirty) saveCue()
                        send({
                            action: "find_replace",
                            project: snapshot.project.id,
                            find: findInput.text,
                            replace: replaceInput.text,
                            language: findTrackPicker.currentValue || "source",
                            case_sensitive: caseSensitiveCheck.checked
                        })
                        findReplaceDialog.close()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: shiftDialog
        title: "Shift Subtitle Timings"
        width: 460
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text {
                text: "Shift timestamps forward (+) or backward (−) in milliseconds. Undo restores original timing."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                color: window.inkSecondary
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text { text: "Offset (ms)"; font.weight: Font.Medium; color: window.inkSecondary }
                StyledSpinBox {
                    id: shiftSpin
                    from: -600000
                    to: 600000
                    stepSize: 100
                    value: 0
                    Layout.fillWidth: true
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Repeater {
                    model: [-1000, -250, 250, 1000]
                    SecondaryButton {
                        required property int modelData
                        text: (modelData > 0 ? "+" : "") + (Math.abs(modelData) >= 1000 ? (modelData / 1000) + "s" : modelData + "ms")
                        implicitHeight: 28
                        Layout.fillWidth: true
                        onClicked: shiftSpin.value = shiftSpin.value + modelData
                    }
                }
            }
            StyledCheckBox {
                id: shiftFromSelected
                text: currentCue
                    ? ("Only shift from selected cue onward (" + stamp(currentCue.start_ms) + " → end)")
                    : "Only shift from selected cue onward"
                enabled: !!currentCue
                checked: false
            }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: shiftDialog.close() }
                PrimaryButton {
                    text: "Apply Shift"
                    enabled: !!snapshot && shiftSpin.value !== 0 && !appState.busy
                    onClicked: {
                        if (dirty) saveCue()
                        send({
                            action: "shift_cues",
                            project: snapshot.project.id,
                            delta_ms: shiftSpin.value,
                            from_ms: (shiftFromSelected.checked && currentCue) ? currentCue.start_ms : null
                        })
                        shiftDialog.close()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: importSubsDialog
        title: "Import Subtitles"
        width: 540
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text {
                text: "Import an existing .srt / .vtt / .ass subtitle file or extract an embedded subtitle track from this video."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                color: window.inkSecondary
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    Text { text: "Import destination"; font.weight: Font.Medium; color: window.inkSecondary }
                    Dropdown {
                        id: importDestPicker
                        Layout.fillWidth: true
                        model: [
                            {code: "source", label: "Replace Original Subtitles"},
                            {code: "translation", label: "Import as Translation Track"}
                        ]
                        textRole: "label"
                        valueRole: "code"
                        currentIndex: importSubTarget === "source" ? 0 : 1
                        onActivated: importSubTarget = currentValue
                    }
                }
                ColumnLayout {
                    visible: importSubTarget === "translation"
                    Layout.preferredWidth: 185
                    spacing: 4
                    Text { text: "Track language"; font.weight: Font.Medium; color: window.inkSecondary }
                    Dropdown {
                        Layout.fillWidth: true
                        model: window.availableTranslationLanguages()
                        textRole: "label"
                        valueRole: "code"
                        currentIndex: Math.max(0, model.findIndex(function(l) { return l.code === importSubLang }))
                        onActivated: importSubLang = currentValue
                    }
                }
            }

            Rectangle { Layout.fillWidth: true; height: 1; color: window.borderSubtle }

            Text { text: "Embedded subtitle tracks in this video"; font.weight: Font.DemiBold; color: window.inkPrimary }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6
                Repeater {
                    model: appState.subtitle_streams || []
                    Rectangle {
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 38
                        radius: 8
                        color: window.bgCanvas
                        border.color: window.borderSubtle
                        border.width: 1
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 8
                            Text {
                                text: "#" + modelData.index + " · " + languageName(modelData.language)
                                    + (modelData.title ? " — " + modelData.title : "")
                                    + " (" + modelData.codec + ")"
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                color: modelData.text_based ? window.inkPrimary : window.inkMuted
                                font.pixelSize: 12
                            }
                            PrimaryButton {
                                text: modelData.text_based ? "Extract & Import" : "Bitmap (unsupported)"
                                implicitHeight: 28
                                enabled: modelData.text_based && !appState.busy
                                onClicked: {
                                    send({
                                        action: "import_subtitles_stream",
                                        project: snapshot.project.id,
                                        stream: modelData.index,
                                        language: importSubTarget === "source" ? "source" : importSubLang
                                    })
                                    importSubsDialog.close()
                                }
                            }
                        }
                    }
                }
                Text {
                    visible: !appState.subtitle_streams || appState.subtitle_streams.length === 0
                    text: "No embedded text subtitle tracks detected in this video."
                    font.pixelSize: 12
                    color: window.inkMuted
                }
            }

            Rectangle { Layout.fillWidth: true; height: 1; color: window.borderSubtle }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                SecondaryButton {
                    text: "Choose .srt / .vtt / .ass File…"
                    enabled: !appState.busy
                    onClicked: {
                        importSubsDialog.close()
                        subtitlesFileDialog.open()
                    }
                }
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Close"; onClicked: importSubsDialog.close() }
            }
        }
    }

    ModalDialog {
        id: onboardingDialog
        title: "Welcome to SubsGen — Quick Setup"
        width: 580
        property string selectedPack: "recommended"
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text {
                text: "SubsGen runs 100% locally on your Mac. Choose a starter model pack to download once for offline use:"
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                color: window.inkSecondary
            }
            Repeater {
                model: [
                    {
                        id: "recommended",
                        title: "All 99 Languages + NLLB-200 Translation (Recommended)",
                        desc: "Whisper Turbo Q5 (CoreML NPU + Metal GPU) + NLLB-200 600M INT8 (best Hebrew/Arabic/EU) · ~1.3 GB",
                        presets: ["turbo-q5", "nllb"],
                        asr: "whisper-turbo-q5",
                        tr: "nllb-200-600m"
                    },
                    {
                        id: "fast-eu",
                        title: "Fastest European / English + NLLB-200 Translation",
                        desc: "NVIDIA Parakeet TDT v3 (Metal GPU · 25 EU langs) + NLLB-200 600M INT8 translator · ~1.2 GB",
                        presets: ["parakeet-tdt", "nllb"],
                        asr: "parakeet-tdt-0-6b-v3",
                        tr: "nllb-200-600m"
                    },
                    {
                        id: "lightweight",
                        title: "Lightweight Transcription Only",
                        desc: "Whisper Small Q5 (CoreML NPU + Metal GPU · 99 langs, fast download) · ~350 MB",
                        presets: ["small-q5"],
                        asr: "whisper-small-q5",
                        tr: ""
                    }
                ]
                Rectangle {
                    required property var modelData
                    property bool isPicked: onboardingDialog.selectedPack === modelData.id
                    Layout.fillWidth: true
                    implicitHeight: packCol.implicitHeight + 20
                    radius: 10
                    color: isPicked ? window.accentSoft : window.bgCanvas
                    border.color: isPicked ? window.accent : window.borderSubtle
                    border.width: isPicked ? 1.5 : 1
                    ColumnLayout {
                        id: packCol
                        anchors.fill: parent
                        anchors.margins: 10
                        spacing: 3
                        Text {
                            text: (parent.parent.isPicked ? "●  " : "○  ") + modelData.title
                            font.weight: Font.DemiBold
                            font.pixelSize: 13
                            color: parent.parent.isPicked ? window.accentInk : window.inkPrimary
                        }
                        Text {
                            text: modelData.desc
                            font.pixelSize: 12
                            color: window.inkSecondary
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: onboardingDialog.selectedPack = modelData.id
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                SecondaryButton {
                    text: "Skip for now"
                    onClicked: {
                        send({action: "dismiss_onboarding"})
                        onboardingDialog.close()
                    }
                }
                Item { Layout.fillWidth: true }
                PrimaryButton {
                    text: "Download & Set Up"
                    enabled: !appState.busy
                    onClicked: {
                        var packs = {
                            "recommended": {presets: ["turbo-q5", "nllb"], asr: "whisper-turbo-q5", tr: "nllb-200-600m"},
                            "fast-eu": {presets: ["parakeet-tdt", "nllb"], asr: "parakeet-tdt-0-6b-v3", tr: "nllb-200-600m"},
                            "lightweight": {presets: ["small-q5"], asr: "whisper-small-q5", tr: ""}
                        }
                        var chosen = packs[onboardingDialog.selectedPack] || packs["recommended"]
                        var req = {
                            action: "install_preset_bundle",
                            presets: chosen.presets,
                            default_asr: chosen.asr
                        }
                        if (chosen.tr) req.default_translation = chosen.tr
                        send(req)
                        onboardingDialog.close()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: batchImportDialog
        title: "Import Multiple Videos"
        width: 540
        onOpened: {
            batchSourceLangPicker.currentIndex = 0
            batchImportTargetsPicker.selectedCodes = ["en"]
            batchImportTargetsPicker.searchQuery = ""
        }
        ColumnLayout {
            width: parent.width
            spacing: 12
            Text {
                text: "Importing " + pendingBatchImportUrls.length + " video(s) into your library with shared language settings:"
                font.weight: Font.DemiBold
                color: window.inkPrimary
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: Math.min(110, batchFileListCol.implicitHeight + 14)
                radius: 8
                color: window.bgCanvas
                border.color: window.borderSubtle
                border.width: 1
                clip: true
                ScrollView {
                    id: batchImportScroll
                    anchors.fill: parent
                    anchors.margins: 7
                    ColumnLayout {
                        id: batchFileListCol
                        width: batchImportScroll.availableWidth
                        spacing: 3
                        Repeater {
                            model: pendingBatchImportUrls
                            Text {
                                required property string modelData
                                text: "• " + decodeURIComponent(modelData.split("/").pop())
                                font.pixelSize: 12
                                color: window.inkSecondary
                                elide: Text.ElideMiddle
                                Layout.fillWidth: true
                            }
                        }
                    }
                }
            }
            Text { text: "Spoken language"; font.weight: Font.Medium; color: window.inkSecondary }
            Dropdown {
                id: batchSourceLangPicker
                Layout.fillWidth: true
                model: window.spokenLanguageOptions()
                textRole: "label"
                valueRole: "code"
                currentIndex: 0
            }
            Text { text: "Translate to"; font.weight: Font.Medium; color: window.inkSecondary }
            TargetLanguagePicker {
                id: batchImportTargetsPicker
                Layout.fillWidth: true
                selectedCodes: ["en"]
                controlsEnabled: !appState.busy
            }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Cancel"; onClicked: batchImportDialog.close() }
                PrimaryButton {
                    text: "Import " + pendingBatchImportUrls.length + " Videos"
                    enabled: !appState.busy && pendingBatchImportUrls.length > 0
                    onClicked: {
                        send({
                            action: "batch_import",
                            paths: pendingBatchImportUrls,
                            source: batchSourceLangPicker.currentValue || "auto",
                            targets: batchImportTargetsPicker.selectedCodes.join(",")
                        })
                        batchImportDialog.close()
                    }
                }
            }
        }
    }

    ModalDialog {
        id: batchQueueDialog
        title: "Batch Processing Queue"
        width: 640
        ColumnLayout {
            width: parent.width
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    text: "Select videos to process sequentially on your Mac:"
                    font.weight: Font.Medium
                    color: window.inkSecondary
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                }
                SecondaryButton {
                    text: "+ Add Videos…"
                    implicitHeight: 30
                    enabled: !appState.busy
                    onClicked: batchVideoDialog.open()
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                GhostButton {
                    text: "Select Unprocessed"
                    implicitHeight: 28
                    onClicked: {
                        var list = appState.history || []
                        selectedBatchIds = list.filter(function(p) { return p.status !== "ready" }).map(function(p) { return p.id })
                    }
                }
                GhostButton {
                    text: "Select All"
                    implicitHeight: 28
                    onClicked: {
                        var list = appState.history || []
                        selectedBatchIds = list.map(function(p) { return p.id })
                    }
                }
                GhostButton {
                    text: "Clear"
                    implicitHeight: 28
                    onClicked: selectedBatchIds = []
                }
                Item { Layout.fillWidth: true }
                Rectangle {
                    implicitHeight: 22
                    implicitWidth: batchSelLbl.implicitWidth + 14
                    radius: 11
                    color: selectedBatchIds.length > 0 ? window.accentSoft : window.bgSubtle
                    border.color: selectedBatchIds.length > 0 ? "#B6DEC6" : window.borderSubtle
                    border.width: 1
                    Text {
                        id: batchSelLbl
                        anchors.centerIn: parent
                        text: selectedBatchIds.length + " selected"
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: selectedBatchIds.length > 0 ? window.accentInk : window.inkMuted
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: Math.min(260, Math.max(96, batchListCol.implicitHeight + 16))
                radius: 10
                color: window.bgCanvas
                border.color: window.borderSubtle
                border.width: 1
                clip: true

                ScrollView {
                    id: batchQueueScroll
                    anchors.fill: parent
                    anchors.margins: 8
                    ColumnLayout {
                        id: batchListCol
                        width: batchQueueScroll.availableWidth
                        spacing: 6

                        Repeater {
                            model: appState.history || []
                            Rectangle {
                                id: batchRow
                                required property var modelData
                                property bool isChecked: selectedBatchIds.indexOf(modelData.id) >= 0
                                Layout.fillWidth: true
                                implicitHeight: 44
                                radius: 8
                                color: isChecked ? window.accentSoft : window.bgCard
                                border.color: isChecked ? "#9FD0B4" : window.borderSubtle
                                border.width: 1

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: toggleBatchId(batchRow.modelData.id)
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 10
                                    spacing: 10

                                    StyledCheckBox {
                                        checked: batchRow.isChecked
                                        onClicked: toggleBatchId(batchRow.modelData.id)
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 1
                                        Text {
                                            text: batchRow.modelData.title
                                            font.weight: Font.Medium
                                            font.pixelSize: 13
                                            color: window.inkPrimary
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                        Text {
                                            text: stamp(batchRow.modelData.duration_ms)
                                                + " · " + languageName(batchRow.modelData.source_language)
                                                + (batchRow.modelData.target_languages && batchRow.modelData.target_languages.length
                                                    ? (" → " + batchRow.modelData.target_languages.join(", "))
                                                    : "")
                                            font.pixelSize: 11
                                            color: window.inkMuted
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                    }
                                    StatusPill { statusText: batchRow.modelData.status }
                                }
                            }
                        }

                        Text {
                            visible: !appState.history || appState.history.length === 0
                            text: "Your library is empty. Click \"+ Add Videos…\" or drop multiple videos onto the window."
                            color: window.inkMuted
                            font.pixelSize: 12
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                            Layout.margins: 8
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 40
                radius: 8
                color: window.bgSubtle
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 8
                    spacing: 8
                    Text {
                        text: "ASR: " + selectedAsrId + "  ·  Translation: " + selectedTranslationId
                            + (detectSpeakers.checked ? "  ·  Diarization ON" : "")
                        font.pixelSize: 12
                        color: window.inkSecondary
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                    GhostButton {
                        text: "Settings…"
                        implicitHeight: 28
                        onClicked: settingsDialog.open()
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                StyledCheckBox {
                    id: batchAutoExport
                    text: "Auto-export subtitle file next to each video"
                    checked: true
                    Layout.fillWidth: true
                }
                Dropdown {
                    id: batchExportFmt
                    enabled: batchAutoExport.checked
                    Layout.preferredWidth: 145
                    model: [
                        {code: "srt", label: "SRT (.srt)"},
                        {code: "vtt", label: "WebVTT (.vtt)"},
                        {code: "ass", label: "ASS (.ass)"}
                    ]
                    textRole: "label"
                    valueRole: "code"
                    currentIndex: 0
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                Item { Layout.fillWidth: true }
                SecondaryButton { text: "Close"; onClicked: batchQueueDialog.close() }
                PrimaryButton {
                    text: "Process Queue (" + selectedBatchIds.length + ")"
                    enabled: !appState.busy && selectedBatchIds.length > 0
                    onClicked: {
                        startedAt = Date.now()
                        stageStartedAt = startedAt
                        elapsedSeconds = 0
                        previousStage = ""
                        send({
                            action: "batch_process",
                            projects: selectedBatchIds.slice(),
                            active_project: snapshot ? snapshot.project.id : "",
                            options: processingOptions(null),
                            auto_export: batchAutoExport.checked,
                            export_format: batchExportFmt.currentValue || "srt"
                        })
                        batchQueueDialog.close()
                    }
                }
            }
        }
    }
}

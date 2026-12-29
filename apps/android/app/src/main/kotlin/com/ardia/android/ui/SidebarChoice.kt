package com.ardia.android.ui

import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue

enum class SidebarSide(val label: String) {
    Left("Left"),
    Right("Right"),
    ;

    companion object {
        fun of(values: Map<SettingKey, SettingValue>): SidebarSide = if ((values[SettingKey.SIDEBAR_ON_RIGHT] as? SettingValue.Bool)?.v1 == true) Right else Left
    }
}

enum class SidebarLayout(val label: String) {
    Bottom("Near your thumb"),
    Top("From the top"),
    ;

    companion object {
        fun of(values: Map<SettingKey, SettingValue>): SidebarLayout = if ((values[SettingKey.SIDEBAR_AT_BOTTOM] as? SettingValue.Bool)?.v1 == false) Top else Bottom
    }
}

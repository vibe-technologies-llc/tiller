package tiller.phone.printer

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network

fun interface NetworkNews {
    fun watch(changed: () -> Unit): AutoCloseable
}

fun networkNewsOf(context: Context) = NetworkNews { changed ->
    val manager = context.getSystemService(ConnectivityManager::class.java)
    val callback =
        object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = changed()

            override fun onLost(network: Network) = changed()

            override fun onLinkPropertiesChanged(network: Network, linkProperties: LinkProperties) = changed()
        }

    manager.registerDefaultNetworkCallback(callback)
    AutoCloseable { manager.unregisterNetworkCallback(callback) }
}

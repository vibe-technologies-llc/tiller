package tiller.phone

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownJob

class PrintService : Service() {
    private val desk by lazy { (application as TillerApplication).desk }

    override fun onCreate() {
        super.onCreate()
        makeChannel()
        val first = notification(null)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIFICATION_ID, first, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        } else {
            startForeground(NOTIFICATION_ID, first)
        }

        desk.attachPrintService(::show)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_PRESS -> intent.getStringExtra(EXTRA_ACTION)?.let(::press)
        }

        return START_NOT_STICKY
    }

    override fun onDestroy() {
        desk.detachPrintService()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun show(job: ShownJob?) {
        if (job == null) {
            stopSelf()
        } else {
            getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, notification(job))
        }
    }

    private fun press(name: String) {
        val action =
            when (name) {
                ACTION_PAUSE -> PrinterAction.Pause
                ACTION_RESUME -> PrinterAction.Resume
                else -> return
            }

        desk.pressFromNotification(action)
    }

    @SuppressLint("NewApi")
    private fun notification(job: ShownJob?): Notification {
        val builder =
            Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.launcher)
                .setContentTitle(job?.name ?: getString(R.string.printing))
                .setContentText(contentText(job))
                .setCategory(Notification.CATEGORY_PROGRESS)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setContentIntent(openApp())

        if (Build.VERSION.SDK_INT >= 36) {
            builder.setStyle(
                Notification.ProgressStyle()
                    .setStyledByProgress(true)
                    .addProgressSegment(Notification.ProgressStyle.Segment(PROGRESS_MAX))
                    .setProgress(job?.let { progressOf(it) } ?: 0),
            )

            if (Build.VERSION.SDK_INT_FULL >= Build.VERSION_CODES_FULL.BAKLAVA_1) {
                builder.setRequestPromotedOngoing(true)
            }
        } else if (job != null) {
            builder.setProgress(PROGRESS_MAX, progressOf(job), false)
        }

        job?.let { addActions(builder, it) }

        return builder.build()
    }

    private fun addActions(builder: Notification.Builder, job: ShownJob) {
        if (job.next.action == PrinterAction.Pause || job.next.action == PrinterAction.Resume) {
            builder.addAction(
                Notification.Action.Builder(
                    null,
                    job.next.label,
                    pressAction(job.next.action),
                ).build(),
            )
        }

        job.cancel?.let { cancel ->
            builder.addAction(Notification.Action.Builder(null, cancel.label, openApp()).build())
        }
        builder.addAction(Notification.Action.Builder(null, job.stop.label, openApp()).build())
    }

    private fun contentText(job: ShownJob?): String {
        if (job == null) {
            return getString(R.string.following_print)
        }

        val facts = job.temperatures.joinToString(", ") { "${it.label} ${it.value}" }
        val printFacts = job.facts.joinToString(", ") { "${it.label} ${it.value}" }
        val left = job.left?.let { getString(R.string.left, it) }
        val stale = if (job.isOld) getString(R.string.not_up_to_date) else null

        return listOfNotNull(
                stale,
                job.headline,
                job.message.takeIf(String::isNotEmpty),
                job.share,
                left,
                printFacts.takeIf(String::isNotEmpty),
                facts.takeIf(String::isNotEmpty),
            )
            .joinToString(" · ")
    }

    private fun progressOf(job: ShownJob): Int = (job.fraction * PROGRESS_MAX).toInt().coerceIn(0, PROGRESS_MAX)

    private fun pressAction(action: PrinterAction): PendingIntent {
        val name = if (action == PrinterAction.Pause) ACTION_PAUSE else ACTION_RESUME
        return PendingIntent.getService(
            this,
            name.hashCode(),
            intent(this, ACTION_PRESS).putExtra(EXTRA_ACTION, name),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    private fun openApp(): PendingIntent =
        PendingIntent.getActivity(
            this,
            REQUEST_OPEN_APP,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun makeChannel() {
        val channel = NotificationChannel(CHANNEL, getString(R.string.printing), NotificationManager.IMPORTANCE_DEFAULT)

        channel.setSound(null, null)
        channel.enableVibration(false)

        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }

    companion object {
        private const val ACTION_PAUSE = "tiller.phone.PAUSE"
        private const val ACTION_PRESS = "tiller.phone.PRESS"
        private const val ACTION_RESUME = "tiller.phone.RESUME"
        private const val CHANNEL = "printing"
        private const val EXTRA_ACTION = "action"
        private const val NOTIFICATION_ID = 1
        private const val PROGRESS_MAX = 1_000
        private const val REQUEST_OPEN_APP = 2

        fun intent(context: Context, action: String = ACTION_PRESS): Intent = Intent(context, PrintService::class.java).setAction(action)
    }
}

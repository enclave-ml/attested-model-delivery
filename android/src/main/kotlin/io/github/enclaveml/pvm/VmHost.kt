// Creates, starts, stops and deletes the protected VM that runs the payload.
package io.github.enclaveml.pvm

import android.content.Context
import android.content.pm.PackageManager
import android.system.virtualmachine.VirtualMachine
import android.system.virtualmachine.VirtualMachineCallback
import android.system.virtualmachine.VirtualMachineConfig
import android.system.virtualmachine.VirtualMachineManager
import java.io.InputStream
import java.util.concurrent.Executors

/** Blocking VM lifecycle. [onStopped] is called when a running VM stops on its own. */
internal class VmHost(
    private val context: Context,
    private val config: PrivateModelConfig,
    private val onStopped: (reason: String) -> Unit,
) {
    @Volatile
    var vm: VirtualMachine? = null
        private set

    val isRunning: Boolean get() = vm?.status == VirtualMachine.STATUS_RUNNING

    /** Starts the VM, creating it on first use, and waits until the payload answers. */
    fun start() {
        if (isRunning) return
        checkPrerequisites()
        val manager = manager()
        val vmConfig = VirtualMachineConfig.Builder(context)
            .setProtectedVm(true)
            .setPayloadBinaryName("libpayload.so")
            .setCpuTopology(VirtualMachineConfig.CPU_TOPOLOGY_MATCH_HOST)
            .setMemoryBytes(config.memoryBytes)
            .setEncryptedStorageBytes(config.storageBytes)
            .apply {
                if (config.debug) {
                    setDebugLevel(VirtualMachineConfig.DEBUG_LEVEL_FULL)
                    setVmOutputCaptured(true)
                }
            }
            .build()
        val machine = manager.get(config.vmName)?.also {
            check(it.config.isCompatibleWith(vmConfig)) {
                "The VM '${config.vmName}' was created with other settings; reset() deletes it"
            }
        } ?: manager.create(config.vmName, vmConfig).also { config.log("Created VM '${config.vmName}'") }

        machine.setCallback(executor, Callback())
        vm = machine
        try {
            machine.run()
            if (config.debug) {
                forwardLines(machine.consoleOutput, "console")
                forwardLines(machine.logOutput, "log")
            }
            waitUntilReady(machine)
        } catch (e: Exception) {
            // Otherwise the next start would see it running and skip waitUntilReady.
            runCatching { stop() }
            throw e
        }
        config.log("VM is running and the payload is ready")
    }

    /** Stops the VM, keeping its encrypted storage. */
    fun stop() {
        val machine = vm ?: return
        vm = null
        if (machine.status != VirtualMachine.STATUS_RUNNING) return
        machine.stop()
        repeat(100) {
            if (machine.status != VirtualMachine.STATUS_RUNNING) return
            Thread.sleep(100)
        }
        error("The VM did not stop within 10 seconds")
    }

    /** Stops and deletes the VM, with its encrypted storage and the model stored there. */
    fun delete() {
        stop()
        val manager = manager()
        // Deleting can fail briefly while the VM shuts down.
        repeat(30) {
            if (manager.get(config.vmName) == null) return
            runCatching { manager.delete(config.vmName) }
            Thread.sleep(200)
        }
        error("Could not delete the VM '${config.vmName}'")
    }

    private fun manager(): VirtualMachineManager =
        context.getSystemService(VirtualMachineManager::class.java)
            ?: error("This device has no virtualization service")

    private fun checkPrerequisites() {
        unavailableReason(context)?.let { error(it) }
    }

    /** Polls the payload until it answers, for up to 60 seconds. */
    private fun waitUntilReady(machine: VirtualMachine) {
        repeat(120) {
            check(machine.status == VirtualMachine.STATUS_RUNNING && vm === machine) { "The VM stopped while starting" }
            if (runCatching { PayloadClient.use(machine) { it.ready() } }.isSuccess) return
            Thread.sleep(500)
        }
        error("The payload did not answer within 60 seconds")
    }

    private fun forwardLines(stream: InputStream?, name: String) {
        if (stream == null) return
        executor.execute {
            runCatching { stream.bufferedReader().forEachLine { config.log("[$name] $it") } }
        }
    }

    /** Reports a VM that stops on its own. Ignores VMs this host already stopped or replaced. */
    private inner class Callback : VirtualMachineCallback {
        private fun stopped(machine: VirtualMachine, reason: String) {
            if (machine !== vm) return
            vm = null
            config.log(reason)
            onStopped(reason)
        }

        override fun onPayloadStarted(vm: VirtualMachine) = Unit

        override fun onPayloadReady(vm: VirtualMachine) = Unit

        override fun onPayloadFinished(vm: VirtualMachine, exitCode: Int) =
            stopped(vm, "The payload exited with code $exitCode")

        override fun onError(vm: VirtualMachine, errorCode: Int, message: String) =
            stopped(vm, "VM error $errorCode: $message")

        override fun onStopped(vm: VirtualMachine, reason: Int) = stopped(vm, "The VM stopped (reason $reason)")
    }

    companion object {
        /** Runs VM callbacks and log forwarding for every host. Idle threads end after a minute. */
        private val executor = Executors.newCachedThreadPool()

        /** The owner's public key (PEM), which the payload reads from the APK. */
        const val OWNER_KEY_ASSET = "owner.pub"

        /** Why this app cannot run a protected VM here, or null if it can. */
        fun unavailableReason(context: Context): String? {
            val permission = "android.permission.MANAGE_VIRTUAL_MACHINE"
            val manager = context.getSystemService(VirtualMachineManager::class.java)
            return when {
                manager == null -> "This device has no virtualization service"
                context.checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED ->
                    "Missing $permission. Grant it with: adb shell pm grant ${context.packageName} $permission"
                manager.capabilities and VirtualMachineManager.CAPABILITY_PROTECTED_VM == 0 ->
                    "This device does not support protected VMs"
                runCatching { context.assets.open(OWNER_KEY_ASSET).close() }.isFailure ->
                    "Missing the owner's public key: add it to the app's assets as $OWNER_KEY_ASSET"
                else -> null
            }
        }
    }
}

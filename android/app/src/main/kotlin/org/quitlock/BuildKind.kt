package org.quitlock

/**
 * Which kind of build this is (docs/src/dev/building.md): a dev build or a
 * release build. A dev build in tester mode ([TesterMode]) is still a dev
 * build. The name is the one the CLI sees in the hello.
 */
enum class BuildKind(val wire: String) {
    DEV("dev"),
    RELEASE("release");

    companion object {
        val current: BuildKind = if (BuildConfig.DEBUG) DEV else RELEASE
    }
}

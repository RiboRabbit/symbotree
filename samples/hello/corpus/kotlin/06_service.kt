interface Named {
    fun name(): String
}

class Service : Named {
    override fun name(): String = "symbotree"
}

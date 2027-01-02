#--- {"source": "require_relative \"./#{a}/b\"\n"}
#--- {"source": "require_relative \".//./a\"\n"}
#--- {"source": "require_relative \"a/./b\"\n"}
#--- {"source": "require_relative \"#{a}./b\"\n"}
#--- {"source": "require_relative './a' './b'\n"}
#--- {"source": "require_relative(<<~A)\n  ./a\nA\n"}
#--- {"source": "require_relative \"\\x2e/./a\"\n"}
#--- {"source": "require_relative a(\"./b\")\n"}
#--- {"source": "a.require_relative(\"./b\", 1)\nrequire_relative\n"}

#--- {"source": "Hash.new(a: 1)\nHash.new a: 1\nHash.new(**a)\nHash.new(capacity: 1, **a)\nHash.new(capacity: 1, a: 1)\nHash.new('capacity': 1)\nHash.new('capacity' => 1)\nHash.new('a': 1)\nHash.new :capacity => 1\n"}
#--- {"source": "Hash.new({a: 1})\nHash.new(1, a: 1)\nHash.new(a: 1) { }\nHash&.new(a: 1)\n::Hash.new \\\n  a: 1, b: 2\nHash.new(a: 1, &b)\na(Hash).new(a: 1)\n"}
#--- {"source": "def a(**) = Hash.new(**)\n"}

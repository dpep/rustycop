#--- {"source": "Hash[]\nputs Hash[]\nputs Hash[1, 2]\n"}
#--- {"source": "Hash[Hash[a]]\nHash[a, Hash[b]]\nHash[[Hash[b]]]\n"}
#--- {"source": "Hash[a(b)]\nHash[a || b]\nHash[a[b]]\nHash[a&.zip]\nHash[a.zip()]\nHash[zip]\nHash[a.zip(&b)]\nHash[(a b)]\nHash[not(a)]\n"}
#--- {"source": "def z\nputs Hash[a: 1].b, c\nputs Hash[a, b] => 1\nx.y = Hash[a: 1]\nx + Hash[a: 1]\nx.+ Hash[a: 1]\nsuper Hash[1, 2]\nyield Hash[1, 2].a[1]\nreturn Hash[1, 2]\na&.b Hash[{a: 1}]\nend\n"}
#--- {"source": "::Hash[a]\nA::Hash[a]\nHash::[](a)\nHash&.[](a)\na(Hash)[1]\nHash[Hash]\nHash[&a]\nHash[a, &b]\n"}
#--- {"source": "def a(*) = Hash[*]\ndef b(**) = Hash[**]\ndef c(*) = Hash[1, *]\n"}
#--- {"source": "Hash[*a, 1]\nHash[<<~A, 1]\n  a\nA\n"}
#--- {"source": "Hash[*a]\ndef a(*) = Hash[*]\n", "config": {"AllowSplatArgument": false}}
#--- {"source": "Hash[*a]\n", "config": {"AllowSplatArgument": null}}

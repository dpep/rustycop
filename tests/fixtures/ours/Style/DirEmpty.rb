#--- {"source": "Dir.entries(a).size == 2\nDir.entries(a).size != 2\n::Dir.entries(a).size > 2\nDir.children(a).size > 0\nDir.children(a).empty?\nDir.each_child(a).none?\n"}
#--- {"source": "Dir.entries(a).size == 0\nDir.entries(a).empty?\nDir.children(a).none?\nDir.children(a).size == 2\nDir.children(a).size < 0\nDir.children(a, b).empty?\nDir.children.empty?\nDir.children(a).empty?(1)\nDir.each_child(a).none? { }\nDir.each_child(a).none?(&b)\nDir.each_child(a) { }.none?\nDir&.children(a).empty?\nDir.children(a)&.empty?\nA::Dir.children(a).empty?\nDir.children(a).size.==(0, 1)\n"}
#--- {"source": "Dir.children(Dir.children(a).empty?).empty?\n!Dir.children(a).empty?\nDir.children(&a).empty?\nDir.children(*a).empty?\n"}
#--- {"source": "Dir.children(a).empty?\n", "ruby": "2.3"}

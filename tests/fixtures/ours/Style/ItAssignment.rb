#--- {"source": "it += 1\nit, (*it, b) = 1\nfor it in a do end\nit ||= 2\na => it\n/(?<it>a)/ =~ b\n"}
#--- {"source": "a { |it| it = it }\na { |(b, *it)| it }\na { |b; it| it }\n->(it) { it = 1 }\n"}
#--- {"source": "a { |it| it.b }\n->(it) { it = 1 }\n"}
#--- {"source": "begin\nrescue => it\nend\n@it = 1\ndef it; end\nit\n"}

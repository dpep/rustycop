#--- {"source": "é + 'é\"\\\\#{a}'\n'é' + b(\"#{c}\") + \"\\u00e9\\n\" + 1\n'#' + '{a}' + b\n\"a\\\\#\" + '{' + b\n"}
#--- {"source": "a + 'b' + (c { 1 } + 'd')\na + ('b' + c)\n('a' + b) + 'c'\na&.+('b')\na.+('b', c)\na.+('b')\n'a'.+\n'a' + __FILE__ + b\n"}
#--- {"source": "a + 'b' +\n  'c'\n'a' +\n  'b'\n'a' + b +\n  'c'\na + <<~A + 'b'\n  c\nA\na + 'b' + c(<<A)\nA\n"}
#--- {"source": "a + %q(b'\"#@c) + %(d\"#{e}) + ?f + 'g' \"h\" + :i.to_s\r\n'a' + b { _1 }\r\n'a' + b\r\n__END__\r\n'a' + b\r\n"}
#--- {"why": "RuboCop corrects what is around another correction on its own.", "source": "'a' + b('c' + d)\n'a' + b + ('c' + (d + 'e'))\n"}
#--- {"config": {"Mode": "conservative"}, "source": "a + 'b'\n'a' + b\n(\"a#{1}\") + 'b'\n\"#{a}\" + 'b'\n'a' + 'b' + c\n"}
#--- {"source": "a + \"\\t\\e\" + '\t' + '\\\\n'\n"}

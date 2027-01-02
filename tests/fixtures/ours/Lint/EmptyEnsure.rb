#--- {"source": "def a\n  b\nensure\nend\nbegin; é; ensure; end\na do\n  b\nrescue\nensure # c\nend\n"}
#--- {"source": "begin\nensure\n  ()\nend\n"}

#--- {"source": "a { it }\na { it() }\na { it 1 }\na { self.it }\na { it { } }\na { it(&b) }\nit\na { |c| b { it } }\na { it = 1; it }\n-> { it }\na { def b; it; end }\na { it.b + it }\na { it do end }\n", "ruby": "3.3"}
#--- {"source": "a { it }\n", "ruby": "3.4"}
#--- {"source": "a { it; c }\n", "ruby": "2.7"}

#--- {"source": "->a { a }\n-> a, b { a }\n->(a) { a }\n-> { a }\n->(a; b) { a }\n-> *a, &b do a end\n"}
#--- {"source": "->(a) { a }\n->a { a }\n->( a, b ) { a }\n-> () { a }\n", "config": {"EnforcedStyle": "require_no_parentheses"}}
#--- {"source": "->(\\\na) { }\n->(a\\\n) { }\n->(a # b\n) { }\n->(\na\n) { }\n", "config": {"EnforcedStyle": "require_no_parentheses"}}

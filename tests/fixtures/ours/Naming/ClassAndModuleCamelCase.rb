#--- {"source": "class A_B < C; end\nmodule A::B_c; end\nclass module_parent::A; end\nclass A_b::C; end\nclass module_parent::A_b; end\nmodule a_b::C; end\nclass É_a; end\nclass Getter_b; end\n"}
#--- {"source": "class A_b; end\nclass A_b_c; end\nclass A_d; end\n", "config": {"AllowedNames": ["A_b", "_d"]}}
#--- {"source": "class A_b; end\n", "config": {"AllowedNames": []}}
#--- {"source": "class A_bA_b_b; end\nclass É_a; end\n", "config": {"AllowedNames": ["A_b", "(?<!b)É_"]}}
#--- {"source": "class É_a; end\n", "config": {"AllowedNames": []}}

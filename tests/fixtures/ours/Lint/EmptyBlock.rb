#--- {"source": "a { }"}
#--- {"source": "a do end"}
#--- {"source": "a { |b| }"}
#--- {"source": "a { |b; c| }"}
#--- {"source": "a { # b\n}"}
#--- {"source": "a {\n  # b\n}"}
#--- {"source": "a { } # b"}
#--- {"source": "a { } # rubocop:disable Lint/EmptyBlock"}
#--- {"source": "a { } # rubocop:disable all"}
#--- {"source": "a { } # rubocop:disable Lint"}
#--- {"source": "a { } # rubocop:disable Lint/EmptyBlock, A/B"}
#--- {"source": "a { } # rubocop:todo Lint/EmptyBlock"}
#--- {"source": "a { } # rubocop:disable A/B"}
#--- {"source": "a { } # rubocop:enable Lint/EmptyBlock"}
#--- {"source": "a { } # rubocop:disable-next Lint/EmptyBlock"}
#--- {"source": "a {\n  # rubocop:disable Lint/EmptyBlock\n}"}
#--- {"source": "a { # rubocop:disable Lint/EmptyBlock\n  # b\n}"}
#--- {"source": "-> { }"}
#--- {"source": "lambda { }"}
#--- {"source": "proc { }"}
#--- {"source": "Proc.new { }"}
#--- {"source": "a.lambda { }"}
#--- {"source": "a.proc { }"}
#--- {"source": "a { () }"}
#--- {"source": "a(<<~A) { }\n  # b\nA"}
#--- {"source": "a(1, # b\n  2) { }"}
#--- {"source": "a\n  .b { } # c"}
#--- {"source": "a { ; }"}
#--- {"source": "Class.new { }"}
#--- {"source": "super { }"}
#--- {"source": "-> { }", "config": {"AllowComments": false, "AllowEmptyLambdas": false}}
#--- {"source": "proc { }", "config": {"AllowComments": false, "AllowEmptyLambdas": false}}
#--- {"source": "a { } # b", "config": {"AllowComments": false, "AllowEmptyLambdas": false}}
#--- {"source": "a {\n  # b\n}", "config": {"AllowComments": false, "AllowEmptyLambdas": false}}
#--- {"source": "Proc.new { }", "config": {"AllowComments": false, "AllowEmptyLambdas": false}}

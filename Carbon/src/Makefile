# Lexer.hs and Parser.hs are generated (not committed): Alex and Happy are
# required. Use them from PATH, falling back to cabal's install dir.
HAPPY ?= $(or $(shell command -v happy 2>/dev/null),$(HOME)/.cabal/bin/happy)
ALEX ?= $(or $(shell command -v alex 2>/dev/null),$(HOME)/.cabal/bin/alex)
GHC = ghc

all: carbon

carbon: Main.hs Parser.hs Lexer.hs Evaluator.hs
	$(GHC) -o carbon Main.hs

Parser.hs: Parser.y
	$(HAPPY) Parser.y

Lexer.hs: Lexer.x
	$(ALEX) Lexer.x

clean:
	rm -f *.hi *.o Parser.hs Lexer.hs carbon

.PHONY: all clean

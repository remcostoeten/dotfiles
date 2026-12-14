.PHONY: build run test golden lint vet tidy install

build:
	go build -trimpath -o bin/secrets ./cmd/secrets

install:
	go build -trimpath -o ../../bin/secrets ./cmd/secrets

run:
	go run ./cmd/secrets

test:
	go test ./...

golden:
	go test ./internal/app/ -run TestFrameGolden -update

lint:
	golangci-lint run ./...

vet:
	go vet ./...

tidy:
	go mod tidy

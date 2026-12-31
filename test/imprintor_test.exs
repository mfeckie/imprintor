defmodule ImprintorTest do
  use ExUnit.Case
  doctest Imprintor

  test "compile_to_pdf with simple template" do
    template = "= Hello \#{sys.inputs.elixir_data.name}\n\nThis is a test document."
    data = %{"name" => "World"}

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        # PDF files start with "%PDF"
        assert String.starts_with?(pdf_binary, "%PDF")
        assert String.contains?(pdf_binary, "Hello World")
        # Recent versions of Typst add tags by default
        assert String.contains?(pdf_binary, "StructTreeRoot")

      {:error, reason} ->
        flunk("Expected successful PDF generation, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_pdf with empty data" do
    template = "= Simple Document\n\nThis document has no variables."

    config = Imprintor.Config.new(template)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0

      {:error, reason} ->
        flunk("Expected successful PDF generation, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_pdf with multiple variables" do
    template = """
    = {{title}}

    *Author:* {{author}}
    *Date:* {{date}}

    {{content}}
    """

    data = %{
      "title" => "Test Document",
      "author" => "Test Author",
      "date" => "2024-01-01",
      "content" => "This is the content of the document."
    }

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0

      {:error, reason} ->
        flunk("Expected successful PDF generation, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_pdf with simple list iteration" do
    template = """
    = Simple List Test

    #for item in sys.inputs.elixir_data.items [
      - #item
    ]
    """

    data = %{
      "items" => ["Apple", "Banana", "Cherry"]
    }

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with simple list, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf with nested data structures and complex iteration" do
    template = """
    = Sales Report

    #for region in sys.inputs.elixir_data.regions [
      == #region.name Region

      *Total Sales:* \\#region.total_sales

      === Products
      #for product in region.products [
        - #product.name: \\#product.revenue
      ]

      ---
    ]
    """

    data = %{
      "regions" => [
        %{
          "name" => "North",
          "total_sales" => 125_000,
          "products" => [
            %{"name" => "Widget A", "revenue" => 45000},
            %{"name" => "Widget B", "revenue" => 35000}
          ]
        },
        %{
          "name" => "South",
          "total_sales" => 98000,
          "products" => [
            %{"name" => "Widget C", "revenue" => 55000},
            %{"name" => "Widget D", "revenue" => 43000}
          ]
        }
      ]
    }

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with nested iteration, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf with list of maps iteration" do
    template = """
    = Employee Directory

    #for employee in sys.inputs.elixir_data.employees [
      == #employee.name

      *Position:* #employee.position
      *Department:* #employee.department
      *Email:* #employee.email

      ---
    ]
    """

    data = %{
      "employees" => [
        %{
          "name" => "Alice Johnson",
          "position" => "Software Engineer",
          "department" => "Engineering",
          "email" => "alice@company.com"
        },
        %{
          "name" => "Bob Smith",
          "position" => "Product Manager",
          "department" => "Product",
          "email" => "bob@company.com"
        },
        %{
          "name" => "Carol Davis",
          "position" => "Designer",
          "department" => "Design",
          "email" => "carol@company.com"
        }
      ]
    }

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with map iteration, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf with product catalog iteration" do
    template = """
    = Product Catalog

    #for product in sys.inputs.elixir_data.products [
      *Price:* \\#product.price
      *Quantity:* #product.quantity
      ---
    ]

    = Summary
    """

    data = %{
      "products" => [
        %{
          "name" => "Laptop Pro",
          "price" => 1299,
          "quantity" => 15
        },
        %{
          "name" => "Wireless Mouse",
          "price" => 49,
          "quantity" => 50
        },
        %{
          "name" => "Gaming Keyboard",
          "price" => 129,
          "quantity" => 0
        }
      ]
    }

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with product catalog, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf with typst package (QR code)" do
    template = """
    #import "@preview/cades:0.3.1": qr-code

    = QR Code Test

    This is a test of the qr-code plugin.

    #qr-code("https://typst.app")

    == Additional Info

    *Website:* #sys.inputs.elixir_data.website
    *Generated on:* #sys.inputs.elixir_data.date
    """

    data = %{
      "website" => "https://typst.app",
      "date" => "2024-01-15"
    }

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with Typst package, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf with atom keys in data structure" do
    template = """
    = {{title}}

    *Author:* {{author}}
    *Version:* {{version}}

    == Features

    #for feature in sys.inputs.elixir_data.features [
      - #feature.name: #feature.description
    ]

    == Status
    *Ready:* {{ready}}
    """

    data = %{
      title: "Project Documentation",
      author: "Development Team",
      version: "1.0.0",
      ready: true,
      features: [
        %{name: "Authentication", description: "User login and registration"},
        %{name: "Dashboard", description: "Main application interface"},
        %{name: "Reports", description: "Data visualization and export"}
      ]
    }

    config = Imprintor.Config.new(template, data)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk("Expected successful PDF generation with atom keys, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_pdf with configured pdf standard" do
    template = """
    #set document(date: datetime.today())

    = PDF Standard Test

    This document should compile with an explicit PDF standard.
    """

    config = Imprintor.Config.new(template, %{}, pdf_standard: "1.7")

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with pdf_standard, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf with invalid pdf standard returns error" do
    template = "= Invalid PDF Standard"
    config = Imprintor.Config.new(template, %{}, pdf_standard: "not-a-real-standard")

    case Imprintor.compile_to_pdf(config) do
      {:ok, _pdf_binary} ->
        flunk("Expected error for invalid pdf_standard, but compilation succeeded")

      {:error, reason} ->
        assert inspect(reason) =~ "Unsupported PDF standard"

      error ->
        flunk("Expected error tuple for invalid pdf_standard, got: #{inspect(error)}")
    end
  end

  test "compile_to_pdf with datetime.today offset" do
    template = """
    #set document(date: datetime.today(offset: 5))

    = Offset Date Test

    *Positive offset:* #datetime.today(offset: 5).display()
    *Negative offset:* #datetime.today(offset: -5).display()
    """

    config = Imprintor.Config.new(template)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with datetime offset, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf supports tagged bytes tuple for pdf.attach" do
    template = """
    #set document(date: datetime.today())

    #pdf.attach(
      "factur-x.xml",
      sys.inputs.elixir_data.factur_x_xml,
      relationship: "alternative",
      mime-type: "application/xml",
      description: "Factur-X XML",
    )

    = Invoice Attachment Test
    """

    data = %{
      "factur_x_xml" => Imprintor.bytes("<factur-x><id>123</id></factur-x>")
    }

    config = Imprintor.Config.new(template, data, pdf_standard: "a-3a")

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with tagged bytes, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf with large file - 500 items with images and QR codes" do
    template = """
    #let qr = plugin("test/typst_plugin_qr.wasm")
    #import "@preview/tiaoma:0.3.0"

    = Large Inventory Report

    *Generated:* #sys.inputs.elixir_data.generated_date
    *Total Items:* #sys.inputs.elixir_data.total_items

    == Product Inventory

    #for item in sys.inputs.elixir_data.items [
      === Product \\#item.id: #item.name

      #grid(
        columns: (1fr, 1fr),
        gutter: 1em,
        [
          *SKU:* #item.sku \
          *Category:* #item.category \
          *Price:* \\$#item.price \
          *Stock:* #item.stock_quantity \
          *Status:* #item.status
        ],
        [
          *QR Code:* \
          #tiaoma.barcode("asdfasdf", "QRCode")
        ]
      )

      *Description:* #item.description

      *Product Image:*
      #rect(
        width: 4cm,
        height: 3cm,
        fill: gradient.linear(rgb("#e1f5fe"), rgb("#bbdefb")),
        stroke: 1pt + gray,
        [
          #align(center + horizon)[
            #text(size: 0.8em, fill: gray)[
              Image: #item.image_url
            ]
          ]
        ]
      )

      *Barcode:* #item.barcode

      #line(length: 100%, stroke: 0.5pt + gray)
      #v(0.5em)
    ]

    == Summary Statistics

    *Total Value:* \\$#sys.inputs.elixir_data.total_value
    *Categories:* #sys.inputs.elixir_data.category_count
    *Low Stock Items:* #sys.inputs.elixir_data.low_stock_count
    """

    # Generate data for 500 items
    items =
      Enum.map(1..1500, fn i ->
        %{
          id: i,
          name: "Product #{i}",
          sku: "SKU-#{String.pad_leading(Integer.to_string(i), 6, "0")}",
          category: Enum.random(["Electronics", "Clothing", "Home & Garden", "Sports", "Books"]),
          price: :rand.uniform(1000) + 10,
          stock_quantity: :rand.uniform(100),
          status: if(:rand.uniform() > 0.8, do: "Low Stock", else: "In Stock"),
          description: "High-quality product #{i} with excellent features and durability.",
          qr_data: "https://inventory.example.com/product/#{i}",
          image_url: "product_#{i}.jpg",
          barcode: "#{:rand.uniform(999_999_999_999)}"
        }
      end)

    total_value = Enum.reduce(items, 0, fn item, acc -> acc + item.price end)
    categories = items |> Enum.map(& &1.category) |> Enum.uniq() |> length()
    low_stock_count = Enum.count(items, fn item -> item.status == "Low Stock" end)

    data = %{
      generated_date: "2025-07-01",
      total_items: 1500,
      items: items,
      total_value: total_value,
      category_count: categories,
      low_stock_count: low_stock_count
    }

    config = Imprintor.Config.new(template, data)

    IO.inspect("Starting large PDF generation test...")
    IO.inspect("Before memory usage: #{:erlang.memory(:total)} bytes")

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")
        # Verify it's a substantial file due to 500 items
        # Should be at least 100KB
        assert byte_size(pdf_binary) > 100_000

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with large file (500 items), got error: #{inspect(reason)}"
        )
    end

    IO.inspect("After memory usage: #{:erlang.memory(:total)} bytes")
  end

  test "maps are iterated in a stable order" do
    data = Map.new(1..20, fn i -> {"key#{i}", i} end)
    keys = data |> Map.keys() |> Enum.map_join(",", &inspect/1)

    template = """
    #assert.eq(sys.inputs.elixir_data.keys(), (#{keys}))
    ok
    """

    assert {:ok, _pdf} = Imprintor.compile_to_pdf(Imprintor.Config.new(template, data))
  end

  test "compile_to_pdf with custom font (Varela Round)" do
    template = """
    #set text(font: "Varela Round", fallback: false)

    = Custom Font Demo

    This document uses the *Varela Round* font for all text.
    """

    config =
      Imprintor.Config.new(template, %{}, extra_fonts: ["test/fonts"])

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        assert String.starts_with?(pdf_binary, "%PDF")

      {:error, reason} ->
        flunk(
          "Expected successful PDF generation with custom font, got error: #{inspect(reason)}"
        )
    end
  end

  test "compile_to_pdf without tags" do
    template = "This is a test document."

    config = Imprintor.Config.new(template, %{}, pdf_tagged: false)

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert is_binary(pdf_binary)
        assert byte_size(pdf_binary) > 0
        # PDF files start with "%PDF"
        assert String.starts_with?(pdf_binary, "%PDF")
        # Tags must be absent
        assert not String.contains?(pdf_binary, "StructTreeRoot")

      {:error, reason} ->
        flunk("Expected successful PDF generation, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_pdf fails when tags are disabled on a standard that requires them" do
    template = "#set document(title: \"Test\", date: auto)\n\nThis is a test document."

    config = Imprintor.Config.new(template, %{}, pdf_tagged: false, pdf_standard: "ua-1")

    case Imprintor.compile_to_pdf(config) do
      {:ok, _pdf_binary} ->
        flunk("Expected PDF generation to fail")

      {:error, reason} ->
        assert reason == "cannot disable PDF tags because they are required by PDF/UA-1"
    end
  end

  test "compile_to_pdf without tags on a standard that does not require them" do
    template =
      "#set document(title: \"Test\", date: datetime.today())\n\nThis is a test document."

    config = Imprintor.Config.new(template, %{}, pdf_tagged: false, pdf_standard: "a-2b")

    case Imprintor.compile_to_pdf(config) do
      {:ok, pdf_binary} ->
        assert String.starts_with?(pdf_binary, "%PDF")
        assert not String.contains?(pdf_binary, "StructTreeRoot")

      {:error, reason} ->
        flunk("Expected successful PDF generation, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_png with simple template" do
    template = "= Hello PNG\n\nThis is a test document rendered to PNG."
    config = Imprintor.Config.new(template)

    case Imprintor.compile_to_png(config) do
      {:ok, [png_binary]} ->
        assert is_binary(png_binary)
        assert byte_size(png_binary) > 0
        # PNG files start with this fixed 8-byte signature
        assert :binary.part(png_binary, 0, 8) == <<137, 80, 78, 71, 13, 10, 26, 10>>

      {:ok, other} ->
        flunk("Expected a single-page PNG result, got: #{inspect(other)}")

      {:error, reason} ->
        flunk("Expected successful PNG generation, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_png respects the ppi option" do
    template = "= PPI Test\n\nThis document is rendered at a custom resolution."

    low_res_config = Imprintor.Config.new(template, %{}, ppi: 72.0)
    high_res_config = Imprintor.Config.new(template, %{}, ppi: 288.0)

    with {:ok, [low_res_png]} <- Imprintor.compile_to_png(low_res_config),
         {:ok, [high_res_png]} <- Imprintor.compile_to_png(high_res_config) do
      # Doubling the ppi twice (72 -> 288 is a 4x increase) should produce a
      # meaningfully larger raster image.
      assert byte_size(high_res_png) > byte_size(low_res_png)
    else
      {:error, reason} ->
        flunk("Expected successful PNG generation, got error: #{inspect(reason)}")
    end
  end

  test "compile_to_png with multiple pages returns one binary per page" do
    template = """
    = Page One

    #pagebreak()

    = Page Two

    #pagebreak()

    = Page Three
    """

    config = Imprintor.Config.new(template)

    case Imprintor.compile_to_png(config) do
      {:ok, pages} when length(pages) == 3 ->
        for png_binary <- pages do
          assert is_binary(png_binary)
          assert byte_size(png_binary) > 0
          assert :binary.part(png_binary, 0, 8) == <<137, 80, 78, 71, 13, 10, 26, 10>>
        end

      {:ok, other} ->
        flunk("Expected three PNG pages, got: #{inspect(length(other))} page(s)")

      {:error, reason} ->
        flunk("Expected successful PNG generation, got error: #{inspect(reason)}")
    end
  end

  describe "Direct to file" do
    setup do
      on_exit(fn ->
        File.rm("test_output.pdf")
      end)

      :ok
    end

    test "compile_to_pdf_file writes PDF to specified file" do
      template = "= Hello File Output\n\nThis document is written directly to a file."
      data = %{"name" => "File Output"}

      config = Imprintor.Config.new(template, data)

      case Imprintor.typst_to_pdf_file(config, "test_output.pdf") do
        {:ok, "test_output.pdf"} ->
          assert File.exists?("test_output.pdf")
          {:ok, pdf_binary} = File.read("test_output.pdf")
          assert is_binary(pdf_binary)
          assert byte_size(pdf_binary) > 0
          assert String.starts_with?(pdf_binary, "%PDF")

        {:error, reason} ->
          flunk("Expected successful PDF file generation, got error: #{inspect(reason)}")
      end
    end

    test "compile_to_pdf_file" do
      template = "= Direct File Test\n\nThis document tests direct file output."
      data = %{"name" => "Direct File"}

      config = Imprintor.Config.new(template, data)

      case Imprintor.compile_to_pdf_file(config, "test_output.pdf") do
        {:ok, "test_output.pdf"} ->
          assert File.exists?("test_output.pdf")
          {:ok, pdf_binary} = File.read("test_output.pdf")
          assert is_binary(pdf_binary)
          assert byte_size(pdf_binary) > 0
          assert String.starts_with?(pdf_binary, "%PDF")

        {:error, reason} ->
          flunk("Expected successful PDF file generation, got error: #{inspect(reason)}")
      end
    end

    test "compile_to_pdf_file with invalid path returns error" do
      template = "= Invalid Path Test\n\nThis document tests invalid file path handling."
      data = %{"name" => "Invalid Path"}

      config = Imprintor.Config.new(template, data)

      invalid_path = "/invalid_path/test_output.pdf"

      case Imprintor.compile_to_pdf_file(config, invalid_path) do
        {:ok, _path} ->
          flunk("Expected error due to invalid file path, but got success.")

        {:error, _reason} ->
          assert true

        error ->
          flunk("Expected error tuple due to invalid file path, got: #{inspect(error)}")
      end
    end

    test "compile_to_pdf_file without tags" do
      template = "= Direct File Test\n\nThis document tests direct file output."

      data = %{"name" => "Direct File"}

      config = Imprintor.Config.new(template, data, pdf_tagged: false)

      case Imprintor.compile_to_pdf_file(config, "test_output.pdf") do
        {:ok, "test_output.pdf"} ->
          assert File.exists?("test_output.pdf")
          {:ok, pdf_binary} = File.read("test_output.pdf")
          assert is_binary(pdf_binary)
          assert byte_size(pdf_binary) > 0
          assert String.starts_with?(pdf_binary, "%PDF")
          # Tags must be absent
          assert not String.contains?(pdf_binary, "StructTreeRoot")

        {:error, reason} ->
          flunk("Expected successful PDF file generation, got error: #{inspect(reason)}")
      end
    end

    test "compile_to_png_file writes a single PNG to the specified file" do
      on_exit(fn -> File.rm("test_output.png") end)

      template = "= Hello PNG File Output\n\nThis document is written directly to a file."
      config = Imprintor.Config.new(template)

      case Imprintor.compile_to_png_file(config, "test_output.png") do
        {:ok, ["test_output.png"]} ->
          assert File.exists?("test_output.png")
          {:ok, png_binary} = File.read("test_output.png")
          assert is_binary(png_binary)
          assert byte_size(png_binary) > 0
          assert :binary.part(png_binary, 0, 8) == <<137, 80, 78, 71, 13, 10, 26, 10>>

        {:error, reason} ->
          flunk("Expected successful PNG file generation, got error: #{inspect(reason)}")
      end
    end

    test "compile_to_png_file writes one PNG per page for multi-page documents" do
      on_exit(fn ->
        File.rm("test_output-1.png")
        File.rm("test_output-2.png")
      end)

      template = """
      = Page One

      #pagebreak()

      = Page Two
      """

      config = Imprintor.Config.new(template)

      case Imprintor.compile_to_png_file(config, "test_output.png") do
        {:ok, ["test_output-1.png", "test_output-2.png"] = paths} ->
          for path <- paths do
            assert File.exists?(path)
            {:ok, png_binary} = File.read(path)
            assert byte_size(png_binary) > 0
            assert :binary.part(png_binary, 0, 8) == <<137, 80, 78, 71, 13, 10, 26, 10>>
          end

        {:ok, other} ->
          flunk("Expected two page-numbered PNG paths, got: #{inspect(other)}")

        {:error, reason} ->
          flunk("Expected successful PNG file generation, got error: #{inspect(reason)}")
      end
    end

    test "compile_to_png_file with invalid path returns error" do
      template = "= Invalid Path Test\n\nThis document tests invalid file path handling."
      config = Imprintor.Config.new(template)

      invalid_path = "/invalid_path/test_output.png"

      case Imprintor.compile_to_png_file(config, invalid_path) do
        {:ok, _paths} ->
          flunk("Expected error due to invalid file path, but got success.")

        {:error, _reason} ->
          assert true

        error ->
          flunk("Expected error tuple due to invalid file path, got: #{inspect(error)}")
      end
    end

    test "compile_to_pdf with large file - 500 items with images and QR codes" do
      template = """
      #let qr = plugin("test/typst_plugin_qr.wasm")
      #import "@preview/tiaoma:0.3.0"

      = Large Inventory Report

      *Generated:* #sys.inputs.elixir_data.generated_date
      *Total Items:* #sys.inputs.elixir_data.total_items

      == Product Inventory

      #for item in sys.inputs.elixir_data.items [
        === Product \\#item.id: #item.name

        #grid(
          columns: (1fr, 1fr),
          gutter: 1em,
          [
            *SKU:* #item.sku \
            *Category:* #item.category \
            *Price:* \\$#item.price \
            *Stock:* #item.stock_quantity \
            *Status:* #item.status
          ],
          [
            *QR Code:* \
            #tiaoma.barcode("asdfasdf", "QRCode")
          ]
        )

        *Description:* #item.description

        *Product Image:*
        #rect(
          width: 4cm,
          height: 3cm,
          fill: gradient.linear(rgb("#e1f5fe"), rgb("#bbdefb")),
          stroke: 1pt + gray,
          [
            #align(center + horizon)[
              #text(size: 0.8em, fill: gray)[
                Image: #item.image_url
              ]
            ]
          ]
        )

        *Barcode:* #item.barcode

        #line(length: 100%, stroke: 0.5pt + gray)
        #v(0.5em)
      ]

      == Summary Statistics

      *Total Value:* \\$#sys.inputs.elixir_data.total_value
      *Categories:* #sys.inputs.elixir_data.category_count
      *Low Stock Items:* #sys.inputs.elixir_data.low_stock_count
      """

      # Generate data for 500 items
      items =
        Enum.map(1..1500, fn i ->
          %{
            id: i,
            name: "Product #{i}",
            sku: "SKU-#{String.pad_leading(Integer.to_string(i), 6, "0")}",
            category:
              Enum.random(["Electronics", "Clothing", "Home & Garden", "Sports", "Books"]),
            price: :rand.uniform(1000) + 10,
            stock_quantity: :rand.uniform(100),
            status: if(:rand.uniform() > 0.8, do: "Low Stock", else: "In Stock"),
            description: "High-quality product #{i} with excellent features and durability.",
            qr_data: "https://inventory.example.com/product/#{i}",
            image_url: "product_#{i}.jpg",
            barcode: "#{:rand.uniform(999_999_999_999)}"
          }
        end)

      total_value = Enum.reduce(items, 0, fn item, acc -> acc + item.price end)
      categories = items |> Enum.map(& &1.category) |> Enum.uniq() |> length()
      low_stock_count = Enum.count(items, fn item -> item.status == "Low Stock" end)

      data = %{
        generated_date: "2025-07-01",
        total_items: 1500,
        items: items,
        total_value: total_value,
        category_count: categories,
        low_stock_count: low_stock_count
      }

      config = Imprintor.Config.new(template, data)
      IO.inspect("Starting large file PDF generation test...")
      IO.inspect("Before file memory usage: #{:erlang.memory(:total)} bytes")

      case Imprintor.compile_to_pdf_file(config, "test_output.pdf") do
        {:ok, _path} ->
          assert true

        {:error, reason} ->
          flunk(
            "Expected successful PDF generation with large file (500 items), got error: #{inspect(reason)}"
          )
      end

      IO.inspect("After file memory usage: #{:erlang.memory(:total)} bytes")
    end
  end

  test "concurrent compiles of multi-pass documents succeed" do
    # Compiles that finish while others run evict the cache mid-flight, which
    # must not break the compiles still running.
    results =
      1..8
      |> Task.async_stream(
        fn n ->
          Imprintor.Config.new(
            "= Page #sys.inputs.elixir_data.n\n#outline()\n= A\n#lorem(400)\n= B\n#lorem(400)",
            %{n: n}
          )
          |> Imprintor.compile_to_pdf()
        end,
        max_concurrency: 8,
        timeout: 60_000
      )
      |> Enum.map(fn {:ok, result} -> result end)

    for result <- results do
      assert {:ok, "%PDF" <> _} = result
    end
  end
end

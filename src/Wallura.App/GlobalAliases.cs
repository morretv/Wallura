// Das Projekt nutzt WinForms nur für das Infobereichs-Symbol (NotifyIcon). Dadurch
// importiert das SDK automatisch System.Windows.Forms, und viele Typnamen sind
// doppeldeutig. Diese Aliase legen die WPF-Bedeutung eindeutig fest.

global using Application = System.Windows.Application;
global using MessageBox = System.Windows.MessageBox;
global using Clipboard = System.Windows.Clipboard;
global using DataFormats = System.Windows.DataFormats;
global using UserControl = System.Windows.Controls.UserControl;
global using TextBox = System.Windows.Controls.TextBox;
global using Button = System.Windows.Controls.Button;
global using CheckBox = System.Windows.Controls.CheckBox;
global using ComboBox = System.Windows.Controls.ComboBox;
global using Image = System.Windows.Controls.Image;
global using Panel = System.Windows.Controls.Panel;
global using Orientation = System.Windows.Controls.Orientation;
global using ContextMenu = System.Windows.Controls.ContextMenu;
global using MenuItem = System.Windows.Controls.MenuItem;
global using Brush = System.Windows.Media.Brush;
global using Brushes = System.Windows.Media.Brushes;
global using Color = System.Windows.Media.Color;
global using KeyEventArgs = System.Windows.Input.KeyEventArgs;
global using OpenFileDialog = Microsoft.Win32.OpenFileDialog;
global using SaveFileDialog = Microsoft.Win32.SaveFileDialog;

global using System.IO;
global using HAlign = System.Windows.HorizontalAlignment;
global using VAlign = System.Windows.VerticalAlignment;
global using TextDataFormat = System.Windows.TextDataFormat;
global using RadioButton = System.Windows.Controls.RadioButton;
global using Rect = Wallura.Core.Layout.Rect;
global using FontFamily = System.Windows.Media.FontFamily;
global using ProgressBar = System.Windows.Controls.ProgressBar;
global using Cursors = System.Windows.Input.Cursors;
global using Point = System.Windows.Point;
global using Size = System.Windows.Size;
global using Path = System.IO.Path;
global using PathShape = System.Windows.Shapes.Path;
